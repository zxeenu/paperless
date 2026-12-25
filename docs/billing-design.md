# Billing and subscriptions: design

How organizations get plans, what plans limit, how requests and payments are decided, and how terms roll over. Agreed on 2026-12-25 and built by 2026-12-26 (§15); each section's **As built** says where the code differs from the plan. How it behaves in detail is in [`features.md`](features.md) (Plans and billing), what's left in [`TODO.md`](../TODO.md).

## 1. Scope

- Every organization is always on a plan, starting on the free one.
- Plans limit **seats**, **storage**, and **each workflow type's starts per term**. A workflow type a plan doesn't include isn't available on it. Plans last a month or a year, except unlimited plans, which never end.
- Organizations request plans and top-up packs. A platform admin approves each request to be billed monthly or with the payment waived, asks for payment now, or declines it. Platform admins can also give any plan directly.
- Payment providers plug in. The bank slip comes first; payments made elsewhere are recorded by hand.
- A limit only refuses new things: invitations, uploads, new workflows. Nothing existing or running is stopped.
- Everything sits behind the `billing` feature flag. Off is for on-premises deployments: nothing is limited and no billing appears.
- Tax is added by region (§9). Out of scope for now: card gateways, discounts, refunds, PDF invoices.

## 2. The `billing` feature flag

- **Off** (the default, and what `setup:fresh:prod` leaves for on-premises): every limit check passes, the billing pages answer `404`, no billing menu items, usage warnings or billing notifications appear, and the hourly `RenewTerms` job (renewals, invoicing, reminders) does nothing.
- Terms are still kept while it's off, and new organizations still get their free term, so switching billing on later works at once.
- **On** for the hosted service, switched on under Features. `setup:fresh:dev` turns it on.

## 3. Money

- Amounts are whole numbers of the currency's smallest unit (laari for MVR), stored as `*_minor` `BIGINT` columns beside a `currency` column. No floating point anywhere.
- `Money { minor: i64, currency }` in `src/money.rs`. Arithmetic is checked and refuses to mix currencies.
- Prices are typed as text (`"1250.50"`) and parsed exactly; more decimals than the currency has is a `422`. The API sends `{ minor, currency }`, and the frontend only formats it.
- **Proration** is the exact ratio on whole days, `amount × days_left ÷ days_in_term`, worked out in `i128` and rounded once, half-up, to the laari, so an invoice can say "18 of 30 days".
- **No basis points.** Usage warning thresholds are whole percentages (80, 100), compared as `used × 100 ≥ limit × threshold`. Tax rates are stored as exact text (`8.00`) and applied in hundredths of a percent as whole numbers. Nothing is converted just to divide.
- Integers in the smallest unit are used instead of the framework's `Decimal`: just as exact, simpler to store and compare in SQLite and Postgres, and the one rounding rule is explicit.

## 4. Plans

- **`plans`:** name, description, `price_minor`, `currency`, `interval` (`month` or `year`; empty for unlimited plans), `max_seats` and `max_storage_bytes` (empty means unlimited), `unlimited`, `is_default` (exactly one plan), `archived_at`.
- **`plan_workflows`:** `plan_id`, `workflow_type` (the `WorkflowType` enum, `electronic_signature` today), `max_per_term` (empty means unlimited). Unique per plan and type. **A type without a row isn't available on that plan.** Workflow types stay a code enum: a new type needs code to run it anyway.
- **`plan_workflow_top_ups`:** `plan_workflow_id`, `workflows` (pack size), `price_minor`, `currency`, `archived_at`. A type on a plan can offer any number of packs (say 10 for 120 MVR, 50 for 500 MVR). Retired packs are archived so past requests still point at them.
- **Unlimited plans** (`unlimited`): no limits at all, every workflow type available including future ones, no price, no packs, and terms that never end. Only a platform admin can assign one; organizations can't request it or see it as an option. For the platform's own organization and anyone given it.
- **The migrations create these plans** (MVR; a yearly plan costs ten months and allows twelve months' workflows), which platform admins then change or archive. Prices are before tax, picked so that 8% GST brings them to round totals (in brackets); Business's 2,500 a month can't be reached exactly, so it comes to 2,499.99. `seeded_prices_come_to_round_totals_with_gst` (`src/billing/mod.rs`) keeps them there.

    | Plan           | Price before tax (with GST)                            | Seats | Storage | E-signature workflows | Packs                                     |
    | -------------- | ------------------------------------------------------ | ----- | ------- | --------------------- | ----------------------------------------- |
    | Free (default) | 0                                                      | 3     | 1 GB    | 10 a month            | none                                      |
    | Starter        | 277.78 (300) a month, 2,777.78 (3,000) a year          | 10    | 10 GB   | 100 a month           | 25 for 92.59 (100)                        |
    | Premium        | 555.56 (600) a month, 5,555.56 (6,000) a year          | 20    | 25 GB   | 250 a month           | 50 for 162.04 (175)                       |
    | Team           | 833.33 (900) a month, 8,333.33 (9,000) a year          | 30    | 50 GB   | 500 a month           | 50 for 138.89 (150), 200 for 462.96 (500) |
    | Business       | 2,314.81 (2,499.99) a month, 23,148.15 (25,000) a year | 100   | 250 GB  | no limit              | none                                      |
    | Unlimited      | only given by platform admins                          |       |         |                       |                                           |
- **Editing a plan:** raised limits and newly added workflow types apply to everyone on it at once. Lowered limits, removed types and price changes apply from each organization's next term.

## 5. Terms

- **`subscriptions`:** one row per term: organization, plan, `starts_at`, `ends_at` (empty on unlimited plans), the price and the seat and storage limits as they were when it started, `next_plan_id` for a scheduled downgrade, `renews_automatically`.
- **`subscription_workflows`:** each available workflow type's limit at the start of the term.
- **Dates are Maldives time.** A month runs to the same day next month, or that month's last day if it's shorter; a year to the same day next year.
- **Limits in force:**
    - Seats and storage: the higher of the plan's current limit and the term's starting limit.
    - A workflow type: the higher of the two for that type, plus this term's approved top-up packs for it. It's available if the current plan or the term's start includes it.
    - An unlimited plan skips all of this.
- **Changes:**
    - Free → paid: a new term starts on approval.
    - Paid → paid upgrade: the same term moves to the new plan, charged the prorated difference; usage so far carries over and the end date stays.
    - Downgrade: at the next term.
    - Renewal: the next term starts when the current one ends.
    - Onto or off an unlimited plan: a platform admin's action. Leaving one starts a normal term from that day.

## 6. Usage and enforcement (billing on)

- **Seats:** current members plus pending invitations, platform admins included. Removing someone frees their seat at once. Checked when an invitation is sent or accepted, and when someone is added from the platform pages, `organization:create` or registration.
- **Storage:** documents, signed copies, signature images and logos, leaving out unfinished, failed and quarantined uploads, payment slips, and anything soft-deleted (deleting frees room at once; purging the files is separate work in `TODO.md`). A live indexed sum: `documents (tenant_id) INCLUDE (size_bytes)` on PostgreSQL, `(tenant_id, size_bytes)` on SQLite.
    - **At upload start** (documents, signatures, logos): used + held + the declared size must fit. _Held_ is the declared size of uploads started in the last hour that haven't finished or failed, so uploads started together can't each fit alone and go over together.
    - **At finish** (`uploads::check`), documents again against the measured size: a file that no longer fits is turned away through `uploads::refuse` (deleted, the uploader told through `UploadFailed`).
    - **Signed copies are always made,** even past the limit: refusing a signature would be worse than going over. New uploads are then refused.
    - A cut limit applies from the next term; files already stored stay, but nothing new fits until there's room.
- **Workflows:** counted per type, by starts this term, packs bought for the term included. Checked at start (`POST /workflows/{document_workflow}/start`) behind a lock on the term's `subscriptions` row, so concurrent starts can't both take the last one. A type the plan doesn't include can't be drafted and is hidden; a type at its limit can be drafted but not started, and the workflow page says why on its disabled Start button (`start_blocked`).
- **Measured, never limited:** uploads this term, and total documents.
- **Refusals** are `409` with what's used, the limit, and what to do (delete documents, wait for the next term, buy a pack, or ask for a bigger plan on the Plan page). Seats keep `422` on their form field.
- **Warnings:** at 80% and 100% of seats, storage and each workflow type, checked after the change that raised usage (an upload finishing, a signed copy, a start, an invitation). `usage_warnings` (term, limit, threshold; unique) sends each once a term, as the `UsageWarning` notification to members who manage the organization, linking to the Plan page; the Plan page shows a banner at 80% or more.
- **Not here:** the nightly recount of the bucket against the database (`TODO.md`).
- **As built:** `CurrentPlan::{ensure_room, fits_once_measured, start_blocked, ensure_workflow_type, ensure_start_allowed}`, `billing::usage::{storage_bytes, held_bytes, workflows_started}` and `billing::warnings`. The finish check applies to signatures and logos too, not only documents. A warning's limit is named in `usage_warnings.limit_name` (`seats`, `storage`, or the workflow type), and a 100% warning stands in for 80% when usage jumps past both at once.

## 7. Requests

- **`orders`:** organization, `kind` (`plan` or `top_up`), total, adjusted total, currency, status, who requested, who decided, when, and the reason.
- **`order_items`:** each line keeps what was bought as it was then: the plan (new, upgrade, downgrade or renewal, with its proration), or a pack (type, size, unit price, quantity). One top-up request can hold several packs.
- **Who requests:** organization admins (`organization.manage`). Platform admins can create requests for an organization too.
- **Giving a plan:** from an organization's Plan & billing page (or the Organizations page), a platform admin can move it to any plan, private ones and Unlimited included, starting now or when the current term ends, with the payment waived, marked paid, billed monthly, or asked for now. It's recorded as an order decided at once, with the reason and any adjusted amount. Whether it renews follows the organization's renewal settings, carried over from the term before (§10); with renewal off, the organization falls back to free when it ends.
- **Status:** `requested` → the platform admin decides:
    - **Approve, bill monthly** → `active_unpaid`: it starts now and goes on the next invoice.
    - **Approve, waive payment** → `waived`: it starts now and is never billed, for a goodwill extension or a deal agreed elsewhere. The reason is kept.
    - **Ask for payment now** → `awaiting_payment`: nothing starts until a reviewed payment arrives, then `paid`.
    - **Decline**, with a reason → `declined`.
    - The organization can withdraw it before then → `cancelled`.
- The reviewer may adjust the amount; both totals are kept.
- **`billing::fulfil(order)`** is the only code that changes terms or adds packs.

```
requested ──Approve, bill monthly──▶ active_unpaid ──1st of month──▶ on the invoice ──paid──▶ settled
    │
    ├──Approve, waive payment──▶ waived (fulfilled, never billed)
    │
    ├──Ask for payment now──▶ awaiting_payment ──they pay (slip)──▶ payment in review
    │                                                       ├──Approve──▶ paid (fulfilled)
    │                                                       └──Reject (reason)──▶ awaiting_payment
    │
    └──Decline (reason)──▶ declined
```

## 8. Payments and providers

- **When payment is due** (bill monthly or pay now) is the platform admin's decision per request. **How money moves** is the payment provider's job. Kept apart, they combine: a future card gateway can pay a monthly invoice too.
- **`payments`:** each try at paying: provider, amount, what it pays (an order or an invoice), the slip's file key or a gateway reference, status (`in_review`, `approved`, `rejected`), the reviewer and any reason.
- **The `PaymentProvider` trait** (planned, with the second provider): a checkout step (instructions, or a redirect) and a way to confirm (a reviewer's approval, or a gateway's webhook). Both end in `fulfil` or settling the invoice. Until a card gateway comes, `payments.provider` (`bank_slip` or `manual`) is enough.
- **The bank slip provider:** the bank details are a Markdown platform setting. Organizations upload a PDF or image up to 10 MB, stored privately under the organization's folder and scanned for malware. A platform admin approves it (runs `fulfil` or marks the invoice paid) or rejects it with a reason, and they can upload again.
- **Off-platform payments:** a platform admin can record a cash or confirmed transfer directly.

## 9. Taxes and monthly invoices

### Taxes

- **Prices are before tax.** A plan has one base price; tax is added by the organization's region, so the same plan costs more where tax is higher. The landing page shows each plan's total with Maldives tax, and the price before it ("300.00 MVR", "a month · 277.78 MVR + 8.00% GST").
- **`tax_rates`:** region, category, name, rate (an exact decimal, such as `8.00`), valid from and until. A change of rate is a new row from its start date, so earlier charges keep theirs. Seeded with Maldives general GST at 8% and Maldives tourism T-GST at 17% (unused until an organization is in the tourism category).
- **Each organization has `region` (default `MV`) and `tax_category` (default `general`),** set by platform admins on its details form.
- **The rate applied** is the one for the organization's region and category in force that day; none means no tax. **Charge tax** (a platform setting, on by default) turns tax on; it's turned off where the platform isn't registered for tax.
- **Every charge is taxed:** a request paid by slip or marked paid, and each invoice. A charge keeps its subtotal, the tax's name and rate, the tax and the total, as charged. Tax is worked out once on the subtotal, rounded half up to the smallest unit.
- **Platform → Taxes** lists the rates and adds a new one.

### Monthly invoices

- **`invoices`** and **`invoice_lines`:** on the 1st (Maldives time), each organization's `active_unpaid` orders from the month before (requests approved to bill monthly, and bill-monthly renewals) become one invoice per currency: a line per order with its amount, the tax, the total, a number in sequence across the platform (`INV-2027-0001`), a due date 14 days on, and status `open`, `paid` or `void`. Each order goes on one invoice (`orders.invoice_id`); nothing owed, no invoice. The hourly job issues them, never twice for a month.
- **Paying:** by slip (`payments` point at an order or an invoice), reviewed as for requests, or marked paid. A paid invoice marks its orders paid. **Void** (with a reason) waives them.
- **Overdue** past the due date, shown on the Billing page. Bill-monthly organizations are trusted, so they keep renewing; dropping one to free is a platform admin's action (**Drop to Free**, ending the term now).
- **Issue invoice now** bills one organization for everything owed so far. Locally only, **Issue invoices** on the Billing page issues last month's at once, as End term does for terms.
- **Pages:** the Plan page shows subtotal, tax and total on what it prices, and an Invoices section with Payment due and the slip upload; Platform → Billing gets Invoices (open, overdue, paid) with the slip review, Mark paid, Void, Drop to Free and Issue invoice now.
- Reminders and notifications for invoices are in §11. Not yet: PDF invoices.

**As built:** `billing::tax` and `billing::invoices`, the `RenewTerms` job issuing invoices after each organization's renewal, and Platform → Taxes. Rates are stored as text (`8.00`) and applied in hundredths of a percent in whole numbers, as SQLite keeps decimals as floats. An invoice bills orders decided up to and including its cutoff (the 1st's midnight, or now). Drop to Free reuses giving a plan (the default plan, waived, from now). Issue invoices locally bills everything owed so far rather than only last month's.

## 10. Renewals and the hourly job (billing on)

- **Renewal settings** live on each term (`subscriptions`) and are copied to the next one:
    - `renews_automatically`, `renewal_payment` (`bill_monthly`, `pay_ahead` or `waived`) and `renewal_price_minor` (a fixed price; empty means the plan's price on the day).
    - Moving to a different plan keeps auto-renew and the payment method but clears the fixed price, which was agreed for the old plan.
    - Platform admins set them from the Organizations page (`PUT /platform/tenants/{tenant}/renewal`). Organizations have no off switch: they schedule Free instead.
- **Giving a plan** starts either now (ending the current term) or when the current term ends (queued like a downgrade), with any of the four payment choices and an optional amount.
- **When a term ends,** in order:
    1. A scheduled plan takes over: the organization's own request (Free included) or one a platform admin queued.
    2. Otherwise, with auto-renew on, the same plan renews; private plans too, archived plans, Free and Unlimited not.
        - `waived`: a waived renewal order, and the next term starts.
        - `bill_monthly`: an owed (`active_unpaid`) renewal order, and the next term starts; collected on the monthly invoice.
        - `pay_ahead`: the renewal was created 7 days before, awaiting payment. Paid, the term renews; unpaid, it's cancelled ("the term ended unpaid") and the organization drops to Free. No grace period.
    3. Otherwise, Free.
- **Scheduling Free** from a paid plan needs no approval and costs nothing. It switches auto-renew off and cancels a pay-ahead renewal awaiting payment.
- **The hourly job** (`RenewTerms`; hourly because terms end at the time of day they started) hands over every ended term, so renewals, queued plans and drops to Free happen on the day without a page load, and creates pay-ahead renewals 7 days before the end. Switching pay-ahead on within 7 days of the end creates the renewal at once. No pay-ahead renewal is created while the organization has a plan request open.
- **The Plan page** says how the term renews: "Renews automatically on {date} for {price}", billed monthly, pay by {date}, or no charge. A pay-ahead renewal shows as Payment due, with the slip upload.
- Reminders before a term ends and for overdue invoices are in §11. Later: a grace period, if one is needed.

## 11. Notifications

- **To organization admins** (members with `organization.manage`, through `notify`, so each person's settings apply; in-app and email on by default; each links to the Plan page):
    - **Request decided:** approved (billed monthly, waived or paid), declined, or asked to pay; a plan a platform admin gives counts too.
    - **Payment reviewed:** a slip approved or rejected (with the reason), or an invoice marked paid.
    - **Invoice:** issued; due in 3 days; overdue the day after its due date, then weekly while open, up to 4 times; voided (with the reason).
    - **Term ending:** 7 days before a term ends when it drops to Free or a pay-ahead renewal awaits payment; again 1 day before while that renewal is unpaid.
    - Plus the usage warnings of §6.
- **Reminders** (due soon, overdue, term ending) run in the hourly `RenewTerms` job; `billing_reminders` (what it's about, which reminder; unique) sends each once. A notification that fails is logged and never fails the billing action.
- **To platform admins and ops:** a **Billing** topic in the ops Telegram group (`TELEGRAM_BILLING_TOPIC_ID`; the group's general topic until it's set) hears of each new request and each slip waiting for review: the organization, what's asked or paid, the amount and a link to the Billing page. The platform sidebar's Billing entry counts what waits (requests to decide and slips to review). No email to platform admins: the ops group is the platform's alert channel.
- **As built:** `billing::notices`, called from the decision, plan, slip review and settlement handlers, `invoices::issue`, the slip listener, the request handler and `RenewTerms`; `BillingReminder` (in `models/invoice.rs`) for `billing_reminders`. A renewal asked for pay-ahead is announced by the 7-day reminder in the same run, since both happen 7 days before the end.

## 12. Pages (billing on)

- **`/organization/plan`** (`organization.manage`): the plan, the term's dates, usage bars for seats, storage and each available workflow type, plus uploads and documents counted (figures only on an unlimited plan). Change plan, Renew, Buy workflows (the plan's packs with quantities). Open requests with checkout when payment is due, invoices, payment history. A banner while anything is at 80% or more.
- **`/platform/plans`:** plans, and for each one its workflow types, limits and packs.
- **`/platform/billing`:** queues for requests and payments to review, plus open and overdue invoices; Issue invoice now. The sidebar counts what waits.
- **`/platform/tax-rates`:** the tax rates by region and category (§9).
- **`/platform/tenants/{tenant}/plan`**, each organization's plan for platform admins (Plan & billing in the Organizations action menu, and organization names on the Billing page): the term and what follows it, renewal settings, the same usage meters the organization sees, and its requests, invoices and payments with the Billing page's actions; Change plan, Renewal, Issue invoice now, Drop to Free and End term (local). The forms, tables and meters are shared components (`TenantPlanForms`, `PlatformBilling`, `UsageMeters`), so the Organizations page keeps its shortcuts to them.

## 13. Security

- Organization billing needs `organization.manage`; the platform pages need a platform admin.
- Every billing action is refused while impersonating.
- Slips are checked for tenant ownership, served privately, and logged when downloaded.
- Decisions and payments are added as new history; nothing is overwritten.

## 14. Migration and setup

- The migrations create the tables and the plans in §4 (`billing::seed_plans`), and give every existing organization a free term from the moment of migration. New organizations get one when they're created.
- Before going live, the create migrations are changed in place rather than followed by alter migrations; rerun `migrate:fresh` after pulling a change to them.
- `setup:fresh:dev` turns `billing` on and puts the platform's organization on Unlimited. `setup:fresh:prod` leaves billing off.

## 15. Build order

All built, in this order:

1. The feature flag, money, plans (workflow types, packs, unlimited), terms, the free default and the migration, plus `/platform/plans`.
2. Requests with their lines, decisions, `fulfil` and packs; the platform's queues; the organization's Plan page. Built before enforcement so the whole request flow could be tried first.
3. Seats enforced; payments and the bank slip; private plans and renewing at a fixed price.
4. Renewals and the hourly job (§10), with a local End term button to try them.
5. Taxes and monthly invoices (§9), with a local Issue invoices button.
6. Storage and workflow limits with usage warnings (§6).
7. Billing notifications and reminders, the ops Billing topic, and each organization's Plan & billing page for platform admins (§11, §12).

Handlers get the plan as an argument (`billing::CurrentPlan`), with limits that limit nothing while the flag is off, so enforcement needs no flag checks of its own. Terms also hand over when read (`billing::current_term`), so a page never shows an ended term between job runs.

**Still open** (`TODO.md`, Plans and billing): purging deleted documents' files after a retention window, a nightly recount of storage against the bucket, sizes not yet recorded for older files, and the `PaymentProvider` trait with a second provider.
