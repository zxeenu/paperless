import { router } from "@inertiajs/react";
import { Button, Group, Modal, Select, Stack, Text, Textarea } from "@mantine/core";
import { useDebouncedValue } from "@mantine/hooks";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { api } from "@/lib/api";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type Level = components["schemas"]["ApprovalLevel"];
type Approver = components["schemas"]["Approver"];

/**
 * Searching the organization's members for someone to sign. Leaves out the viewer, who can't add
 * themselves, and whoever already signs in the workflow.
 */
function MemberSelect({
    signing,
    enabled,
    value,
    onChange,
    label,
    description,
    required,
}: {
    signing: string[];
    enabled: boolean;
    value: string | null;
    onChange: (userId: string | null) => void;
    label: string;
    description?: string;
    required?: boolean;
}) {
    const { t } = useTranslation("workflows");

    const { user_id: viewerId } = useSharedPageProps();
    const [search, setSearch] = useState("");
    const [debouncedSearch] = useDebouncedValue(search.trim(), 250);

    const people = useQuery({
        queryKey: ["eligible-signatories", debouncedSearch],
        enabled,
        queryFn: async () => {
            const { data, error } = await api.GET("/eligible-signatories", {
                params: { query: { search: debouncedSearch || undefined, page: 1 } },
                headers: { Accept: "application/json", "X-Requested-With": "XMLHttpRequest" },
            });
            if (error || !data) throw new Error(t("workflowSignatoryChanges.couldNotLoadMembers"));

            return data.signatories;
        },
    });

    const options = (people.data ?? [])
        .filter((person) => person.id !== viewerId && !signing.includes(person.id))
        .map((person) => ({ value: person.id, label: `${person.name} (${person.email})` }));

    return (
        <Select
            label={label}
            description={description}
            required={required}
            placeholder={t("workflowSignatoryChanges.searchByNameOr")}
            searchable
            clearable={!required}
            searchValue={search}
            onSearchChange={setSearch}
            filter={({ options }) => options}
            data={options}
            value={value}
            onChange={onChange}
            nothingFoundMessage={
                people.isFetching
                    ? t("workflowSignatoryChanges.searching")
                    : t("workflowSignatoryChanges.nobodyFound")
            }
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

    const [reason, setReason] = useState("");
    const [replacementId, setReplacementId] = useState<string | null>(null);
    const [sending, setSending] = useState(false);

    const mustReplace =
        removing !== null &&
        !removing.level.approvers.some(
            (approver) =>
                approver.participant_id !== removing.approver.participant_id && approver.waiting,
        );

    function close() {
        setReason("");
        setReplacementId(null);
        onClose();
    }

    function submit() {
        if (!removing) return;

        router.delete(
            url.DELETE("/workflows/{document_workflow}/signatories/{participant}", {
                params: {
                    path: {
                        document_workflow: workflowId,
                        participant: removing.approver.participant_id,
                    },
                },
            }),
            {
                data: { reason, ...(replacementId ? { replacement_user_id: replacementId } : {}) },
                preserveScroll: true,
                onStart: () => setSending(true),
                onFinish: () => setSending(false),
                onSuccess: close,
            },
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
                    <MemberSelect
                        label={t("workflowSignatoryChanges.signInTheirPlace")}
                        description={t("workflowSignatoryChanges.theirBoxesArePlaced")}
                        required={mustReplace}
                        signing={signing}
                        enabled={removing !== null}
                        value={replacementId}
                        onChange={setReplacementId}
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
                        onChange={(event) => setReason(event.currentTarget.value)}
                    />
                    <Group justify="flex-end">
                        <Button variant="default" onClick={close} data-autofocus>
                            {t("workflowSignatoryChanges.keepThem")}
                        </Button>
                        <Button
                            color="red"
                            loading={sending}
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

    const [userId, setUserId] = useState<string | null>(null);
    const [sending, setSending] = useState(false);

    function close() {
        setUserId(null);
        onClose();
    }

    function submit() {
        if (!level || !userId) return;

        router.post(
            url.POST("/workflows/{document_workflow}/signatories", {
                params: { path: { document_workflow: workflowId } },
            }),
            { level: level.level, user_id: userId },
            {
                preserveScroll: true,
                onStart: () => setSending(true),
                onFinish: () => setSending(false),
                onSuccess: close,
            },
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
                    <MemberSelect
                        label={t("workflowSignatoryChanges.member")}
                        signing={signing}
                        enabled={level !== null}
                        value={userId}
                        onChange={setUserId}
                    />
                    <Group justify="flex-end">
                        <Button variant="default" onClick={close}>
                            {t("workflowSignatoryChanges.cancel")}
                        </Button>
                        <Button loading={sending} disabled={!userId} onClick={submit}>
                            {t("workflowSignatoryChanges.add")}
                        </Button>
                    </Group>
                </Stack>
            )}
        </Modal>
    );
}
