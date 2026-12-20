---

name: settings-and-notifications
description: How this app adds a setting or a notification that the platform, each organization (and for notifications, each member) can choose, where a higher level can set a value and lock it. Covers organization settings (`ConfigKey`, with platform rules for every organization and for one), platform-only settings (`PlatformConfigKey`), notification types and their channels, sending with `notify`, and when a feature flag fits instead. Use when adding or changing a setting, a notification, or anything an organization should be able to configure.
---

# Settings and notifications

Anything an organization can configure is layered, so the platform stays in charge: each level sets a value and says whether the level below may change it ("may change this", stored as `overridable`). A level that doesn't allow changes decides. Otherwise the lowest level that chose wins. A missing row inherits from above. A choice made under a lock is **kept, just ignored**, so it applies again once the lock is lifted. Never delete or rewrite a lower level's rows when a lock is set.

Pick the kind first:

| You want                                                      | Use                                | Levels                                                                                                  |
| ------------------------------------------------------------- | ---------------------------------- | ------------------------------------------------------------------------------------------------------- |
| A value an organization chooses (text, on/off, number, JSON)  | `ConfigKey`                        | default → platform rule for every organization → platform rule for this organization → the organization |
| Who gets told about something, on which channel               | `NotificationType`                 | default → platform → organization → member                                                              |
| A value only the platform has                                 | `PlatformConfigKey`                | default → platform                                                                                      |
| Code that's switched on or off, being rolled out, or paid for | a feature flag (`src/features.rs`) | platform, and per organization by platform admins only                                                  |

Make organization behaviour a `ConfigKey` by default. That gets the platform rules and the UI for free. Use a feature flag only for whether a piece of the product exists for an organization, not for how it behaves.

## Organization settings (`ConfigKey`)

Everything is in `src/models/dynamic_tenant_config.rs`.

1. Add a variant to `ConfigKey` with `#[serde(rename = "area.name")]`, and add the same name to `name()`. A unit test checks that the two match and that the default fits the type.
2. Add it to `ConfigKey::ALL`. That order is the order on every settings screen, and tests index into it (`configs.2.key`), so **append** new keys to the end.
3. Fill in `label()`, `description()`, `value_type()` (`String`, `Bool`, `Number`, `Object`, `LanguageList`, `Choice` with its `options()`, or `Language`) and `default_value()`. Write the description for an organization admin: what it changes and who notices. It's shown on the organization's page and on both platform screens.
4. Saving routes check values with `dynamic_tenant_config::ensure_fits` (the type's and key's `check`, plus that a `LanguageList`'s codes are turned-on languages); use it in any new route that saves one. A type with something to choose from fills `choices` through `choices_for`. A setting not ready to offer can be `hidden_by_default()`: hidden until the platform sets a rule for it.
5. For a stricter check than the type, such as a range or a list of allowed words, override `check` for that key. `check` runs on every save at every level, and a stored value that no longer passes counts as unset. For a clamp applied when the value is read, add a typed reader instead (below).
6. Read the value through the resolver, **never** by querying `dynamic_tenant_configs`, which holds only the organization's own choice:
    - `DynamicTenantConfig::flag(tenant_id, key)`, `::text`, `::number` or `::current` give the value that applies.
    - Add a typed reader next to `documents_per_page` when callers need a clamped or converted value.
    - `DynamicTenantConfig::resolved(tenant_id, key)` also gives `decided_by` (a `ConfigLevel`) and `organization_may_change`.

That's all. The organization's page (`/organization`), the platform's "Organization settings" section on `/platform/settings`, and the Settings drawer on `/platform/tenants` all list `ConfigKey::ALL`, with an input that suits the type. No migration, route or page change is needed.

How the levels combine is `resolve_config`. The platform's rule for one organization (`tenant_config_rules`) **replaces** its rule for every organization (`platform_config_rules`), locked or not. Then the organization's own value (`dynamic_tenant_configs`) applies if the rule allows it. When locked, `PUT`/`DELETE /organization/configs/{key}` answer `409`, and the row shows "Set by the platform". A rule can also be **hidden** (`hidden`, always locked): the value still applies, but the setting is left out of the organization's page and its `PUT`/`DELETE` answer `404`, as if it didn't exist. So a new behaviour can ship on by default and be shown only to the organizations that should be able to turn it off. `/platform/settings` shows each setting in every organization, with an Edit for that organization's own rule.

Empty text is a real value: `ConvertEmptyStringsToNull` leaves the `value` field alone (`src/app.rs`). Keep request bodies for settings using a field named `value`.

### Testing

The levels themselves are covered in `tests/config_rules.rs` and the unit tests on `resolve_config`, so don't test them again. Test what the setting **does**. Store a value the way an organization would (`PUT /organization/configs/{key}` on the organization's domain), or the way the platform would (`PUT /platform/config-rules/{key}` or `/platform/tenants/{tenant}/config-rules/{key}` with `{ "value": …, "overridable": false }`). Then assert the behaviour where it's used. `tests/config_rules.rs::a_locked_rule_reaches_where_the_setting_is_used` is the pattern.

## Platform-only settings (`PlatformConfigKey`)

These are in `src/models/dynamic_platform_config.rs`, and the steps are the same as for `ConfigKey`. They're read with `DynamicPlatformConfig::current(key)`, edited on `/platform/settings`, and set from the console with `laravel settings:set <key> <value>`. Organizations never see them. Use them for limits and switches that make no sense per organization, such as the largest PDF upload.

## Notifications

Types and their defaults are in `src/models/notification_setting.rs`. Sending is in `src/notifications/mod.rs`.

1. Add a variant to `NotificationType` with a doc comment saying who gets it, then add it to `ALL` and to `name()` (snake_case, matching serde), `label()` and `description()`. The label and description are what people read on every notification settings screen ("Your signature is needed", "A workflow reached a level you sign in."), so write them from the recipient's side.
2. Decide its defaults in `on_by_default(channel)`:
    - **In app:** always.
    - **Email:** for what needs the person, or what they'd act on.
    - **Telegram:** only for what needs them soon.

    `channels()` lists where it can go at all (every channel by default).
3. Send it where the thing happens, usually inside the same transaction:

    ```rust
    notify(
        tenant_id,
        &[user_id],
        Notification {
            r#type: NotificationType::UploadFailed,
            title: crate::text!("notifications.wasntUploaded2", filename = name),
            body: crate::text!("notifications.theUploadOfNever", filename = name),
            path: Some(documents_page::path()), // where it leads in the organization
        },
    )
    .await?;
    ```

    `notify` works out, for each person and channel, whether it goes out, using `NotificationSettings` (`for_user`). It records every delivery, sent or skipped, and waits for the transaction to commit before broadcasting or queueing email. **Never** check the settings yourself before calling it, and never send mail or Telegram for a notification directly.

The settings screens (`/platform/notifications`, `/organization/notifications`, and the Notifications tab in Settings) list every type and channel from `NotificationType::ALL`, so nothing else needs adding. Telegram is a channel only where `available_channels` allows it: the platform's `telegram` flag, the organization's `telegram_notifications`, and a connected account.

### Testing

See `tests/notifications.rs`. Trigger the real action, then assert the `NotificationDelivery` rows (`delivery(&user, channel)`) or `mail::fake()`'s queued `NotificationEmail`. To test a choice, set it at the level that makes it (`PUT /platform/notification-settings/{type}/{channel}`, `/organization/notification-settings/…`, `/settings/notifications/…`), as `each_level_decides_unless_the_one_above_allows_no_changes` does.

## Never

- **Store defaults as rows below the platform.** A row is a choice, and a stored organization or member value hides the platform's later starting values. `laravel settings:defaults` writes platform rows only, for that reason.
- **Branch on `decided_by` in behaviour.** Code uses the resolved value; the level is for screens.
- **Add a per-organization switch as a new column on `tenants`, or a one-off table.** Make it a `ConfigKey`.

## After a change

- Run `cargo test` and `cargo clippy --all-targets`. If props or routes changed, also run `npm run types:api`, `npm run types:check` and `npm run check`.
- Record it with the `updating-roadmap` skill. A new setting or notification is something people notice, so it also goes in `resources/changelog/whats-new.md`.
