import { router } from "@inertiajs/react";
import { Alert, Anchor, Badge, Button, Group, Loader, Modal, Stack, Text } from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import MemberSelect from "@/components/MemberSelect";
import { api, JSON_HEADERS } from "@/lib/api";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PendingSignature = components["schemas"]["PendingSignature"];

/**
 * Removing a member from the organization. Running workflows they still have to sign are listed
 * first, each with a member to sign in their place; any left empty keep waiting on them.
 */
export default function RemoveMemberModal({
    member,
    onClose,
}: {
    member: { id: string; name: string } | null;
    onClose: () => void;
}) {
    const { t } = useTranslation("users");

    const [replacements, setReplacements] = useState<Record<string, string>>({});
    const [sending, setSending] = useState(false);

    const pending = useQuery({
        queryKey: ["pending-signatures", member?.id],
        enabled: member !== null,
        queryFn: async () => {
            const { data, error } = await api.GET("/users/{user}/pending-signatures", {
                params: { path: { user: member?.id ?? "" } },
                headers: JSON_HEADERS,
            });
            if (error || !data) throw new Error(t("removeMemberModal.couldNotLoadTheir"));

            return data.signatures;
        },
    });

    function close() {
        setReplacements({});
        onClose();
    }

    function submit() {
        if (!member) return;

        router.delete(
            url.DELETE("/users/{user}/membership", { params: { path: { user: member.id } } }),
            {
                data: {
                    replacements: Object.entries(replacements).map(([participant_id, user_id]) => ({
                        participant_id,
                        user_id,
                    })),
                },
                preserveScroll: true,
                onStart: () => setSending(true),
                onFinish: () => setSending(false),
                onSuccess: close,
            },
        );
    }

    const signatures = pending.data ?? [];
    const leftWaiting = signatures.filter((signature) => !replacements[signature.participant_id]);

    return (
        <Modal
            opened={member !== null}
            onClose={close}
            size="lg"
            title={
                member
                    ? t("removeMemberModal.removeFromTheOrganization", { name: member.name })
                    : undefined
            }
        >
            {member && (
                <Stack gap="md">
                    <Text size="sm">{t("removeMemberModal.theyLoseAccessStraight")}</Text>

                    {pending.isPending && <Loader size="sm" />}
                    {pending.isError && (
                        <Alert color="red">{t("removeMemberModal.couldNotLoadThe")}</Alert>
                    )}

                    {signatures.length > 0 && (
                        <Stack gap="sm">
                            <Text size="sm" fw={500}>
                                {t("removeMemberModal.stillHasToSign", {
                                    name: member.name,
                                    count: signatures.length,
                                })}
                            </Text>
                            {signatures.map((signature) => (
                                <ReplacementRow
                                    key={signature.participant_id}
                                    signature={signature}
                                    excluded={member.id}
                                    value={replacements[signature.participant_id] ?? null}
                                    onChange={(userId) =>
                                        setReplacements((current) => {
                                            const next = { ...current };
                                            if (userId) next[signature.participant_id] = userId;
                                            else delete next[signature.participant_id];

                                            return next;
                                        })
                                    }
                                />
                            ))}
                            {leftWaiting.length > 0 && (
                                <Alert color="orange">
                                    {t("removeMemberModal.willWait", { count: leftWaiting.length })}
                                </Alert>
                            )}
                        </Stack>
                    )}

                    <Group justify="flex-end">
                        <Button variant="default" onClick={close} data-autofocus>
                            {t("removeMemberModal.cancel")}
                        </Button>
                        <Button
                            color="red"
                            loading={sending}
                            disabled={pending.isPending}
                            onClick={submit}
                        >
                            {Object.keys(replacements).length > 0
                                ? t("removeMemberModal.replaceAndRemove")
                                : t("removeMemberModal.remove")}
                        </Button>
                    </Group>
                </Stack>
            )}
        </Modal>
    );
}

function ReplacementRow({
    signature,
    excluded,
    value,
    onChange,
}: {
    signature: PendingSignature;
    excluded: string;
    value: string | null;
    onChange: (userId: string | null) => void;
}) {
    const { t } = useTranslation("users");

    return (
        <Stack gap={4}>
            <Group gap="xs" wrap="nowrap">
                <Anchor
                    href={url.GET("/workflows/{document_workflow}/approvals", {
                        params: { path: { document_workflow: signature.workflow_id } },
                    })}
                    size="sm"
                    fw={500}
                    target="_blank"
                >
                    {signature.workflow_name}
                </Anchor>
                <Text size="xs" c="dimmed">
                    {signature.level_name}
                </Text>
                {signature.active && (
                    <Badge size="xs" variant="light" color="blue">
                        {t("removeMemberModal.theirTurnNow")}
                    </Badge>
                )}
            </Group>
            {signature.can_replace ? (
                <MemberSelect
                    size="xs"
                    placeholder={t("removeMemberModal.leaveThemInPlace")}
                    clearable
                    excluded={[excluded]}
                    value={value}
                    onChange={onChange}
                    nothingFound={t("removeMemberModal.noMembersFound")}
                />
            ) : (
                <Text size="xs" c="dimmed">
                    {t("removeMemberModal.youCanTChange")}
                </Text>
            )}
        </Stack>
    );
}
