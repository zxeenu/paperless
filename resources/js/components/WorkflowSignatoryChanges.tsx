import { useForm } from "@inertiajs/react";
import { Button, Group, Modal, Stack, Text, Textarea } from "@mantine/core";
import type { ComponentProps } from "react";
import { useTranslation } from "react-i18next";
import MemberSelect from "@/components/MemberSelect";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type Level = components["schemas"]["ApprovalLevel"];
type Approver = components["schemas"]["Approver"];

/**
 * Searching the organization's members for someone to sign. Leaves out the viewer, who can't add
 * themselves, and whoever already signs in the workflow.
 */
function SignatorySelect({
    signing,
    ...props
}: { signing: string[] } & Omit<ComponentProps<typeof MemberSelect>, "excluded" | "nothingFound">) {
    const { t } = useTranslation("workflows");

    const { user_id: viewerId } = useSharedPageProps();

    return (
        <MemberSelect
            {...props}
            excluded={viewerId ? [viewerId, ...signing] : signing}
            placeholder={t("workflowSignatoryChanges.searchByNameOr")}
            clearable={!props.required}
            filter={({ options }) => options}
            nothingFound={t("workflowSignatoryChanges.nobodyFound")}
        />
    );
}

/**
 * Removing a signatory who hasn't decided, with the reason they and the creator are told, and
 * optionally someone to sign in their place. The last one a level waits for must be replaced: a
 * level only finishes with approvals.
 */
export function RemoveSignatoryModal({
    workflowId,
    removing,
    signing,
    onClose,
}: {
    workflowId: string;
    removing: { approver: Approver; level: Level } | null;
    /** Who already signs in the workflow, so they aren't offered as the replacement. */
    signing: string[];
    onClose: () => void;
}) {
    const { t } = useTranslation("workflows");

    const form = useForm({ reason: "", replacement_user_id: null as string | null });
    const { reason, replacement_user_id: replacementId } = form.data;

    const mustReplace =
        removing !== null &&
        !removing.level.approvers.some(
            (approver) =>
                approver.participant_id !== removing.approver.participant_id && approver.waiting,
        );

    function close() {
        form.reset();
        onClose();
    }

    function submit() {
        if (!removing) return;

        form.transform(({ reason, replacement_user_id }) => ({
            reason,
            ...(replacement_user_id ? { replacement_user_id } : {}),
        }));
        form.delete(
            url.DELETE("/workflows/{document_workflow}/signatories/{participant}", {
                params: {
                    path: {
                        document_workflow: workflowId,
                        participant: removing.approver.participant_id,
                    },
                },
            }),
            { preserveScroll: true, onSuccess: close },
        );
    }

    return (
        <Modal
            opened={removing !== null}
            onClose={close}
            title={
                removing
                    ? t("workflowSignatoryChanges.remove", { name: removing.approver.name })
                    : undefined
            }
        >
            {removing && (
                <Stack gap="md">
                    <Text size="sm">
                        {t("workflowSignatoryChanges.removing", {
                            name: removing.approver.name,
                            level: removing.level.name,
                        })}{" "}
                        {mustReplace
                            ? t("workflowSignatoryChanges.theyReTheLast", {
                                  name: removing.level.name,
                              })
                            : t("workflowSignatoryChanges.youCanChooseSomeone")}
                    </Text>
                    <SignatorySelect
                        label={t("workflowSignatoryChanges.signInTheirPlace")}
                        description={t("workflowSignatoryChanges.theirBoxesArePlaced")}
                        required={mustReplace}
                        signing={signing}
                        enabled={removing !== null}
                        value={replacementId}
                        onChange={(userId) => form.setData("replacement_user_id", userId)}
                    />
                    <Textarea
                        label={t("workflowSignatoryChanges.reason")}
                        description={t("workflowSignatoryChanges.theyAndTheWorkflow")}
                        placeholder={t("workflowSignatoryChanges.suchAsTheyVe")}
                        autosize
                        minRows={3}
                        maxLength={1000}
                        required
                        value={reason}
                        onChange={(event) => form.setData("reason", event.currentTarget.value)}
                    />
                    <Group justify="flex-end">
                        <Button variant="default" onClick={close} data-autofocus>
                            {t("workflowSignatoryChanges.keepThem")}
                        </Button>
                        <Button
                            color="red"
                            loading={form.processing}
                            disabled={reason.trim() === "" || (mustReplace && !replacementId)}
                            onClick={submit}
                        >
                            {replacementId
                                ? t("workflowSignatoryChanges.replace")
                                : t("workflowSignatoryChanges.remove2")}
                        </Button>
                    </Group>
                </Stack>
            )}
        </Modal>
    );
}

/** Adding a member to a level that hasn't finished. Their boxes are placed afterwards. */
export function AddSignatoryModal({
    workflowId,
    level,
    signing,
    onClose,
}: {
    workflowId: string;
    level: Level | null;
    /** Who already signs in the workflow, so they aren't offered again. */
    signing: string[];
    onClose: () => void;
}) {
    const { t } = useTranslation("workflows");

    const form = useForm({ user_id: null as string | null });
    const userId = form.data.user_id;

    function close() {
        form.reset();
        onClose();
    }

    function submit() {
        if (!level || !userId) return;

        form.transform(({ user_id }) => ({ level: level.level, user_id }));
        form.post(
            url.POST("/workflows/{document_workflow}/signatories", {
                params: { path: { document_workflow: workflowId } },
            }),
            { preserveScroll: true, onSuccess: close },
        );
    }

    return (
        <Modal
            opened={level !== null}
            onClose={close}
            title={
                level
                    ? t("workflowSignatoryChanges.addASignatoryTo", { name: level.name })
                    : undefined
            }
        >
            {level && (
                <Stack gap="md">
                    <Text size="sm">
                        {level.status === "active"
                            ? t("workflowSignatoryChanges.theyReAskedTo")
                            : t("workflowSignatoryChanges.theyReToldThey")}
                    </Text>
                    <SignatorySelect
                        label={t("workflowSignatoryChanges.member")}
                        signing={signing}
                        enabled={level !== null}
                        value={userId}
                        onChange={(next) => form.setData("user_id", next)}
                    />
                    <Group justify="flex-end">
                        <Button variant="default" onClick={close}>
                            {t("workflowSignatoryChanges.cancel")}
                        </Button>
                        <Button loading={form.processing} disabled={!userId} onClick={submit}>
                            {t("workflowSignatoryChanges.add")}
                        </Button>
                    </Group>
                </Stack>
            )}
        </Modal>
    );
}
