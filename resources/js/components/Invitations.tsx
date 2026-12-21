import { router } from "@inertiajs/react";
import { Badge, Button, Group, Paper, Stack, Text } from "@mantine/core";
import { modals } from "@mantine/modals";
import { IconMailForward, IconMailOff } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import { PasswordLink } from "@/components/PasswordLink";
import i18n from "@/i18n";
import { confirm } from "@/lib/confirm";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

export type Invitation = components["schemas"]["InvitationListItem"];

/** Opens the invitation link an action returned; only in local development, where email goes to a log. */
export function showInvitationLink(flash: Record<string, unknown>, email: string, message: string) {
    const link = flash.invitation_link;
    if (typeof link !== "string") return;

    const id = modals.open({
        title: i18n.t("users:index.invitationFor", { email }),
        children: (
            <PasswordLink
                message={message}
                link={link}
                note={i18n.t("users:index.itWorksOnceFor")}
                onDone={() => modals.close(id)}
            />
        ),
    });
}

function resendInvitation(invitation: Invitation, platform: boolean) {
    const params = { path: { user_creation_request: invitation.id } };

    router.post(
        platform
            ? url.POST("/platform/invitations/{user_creation_request}/email", { params })
            : url.POST("/user-creation-requests/{user_creation_request}/email", { params }),
        {},
        {
            preserveScroll: true,
            onSuccess: (page) =>
                showInvitationLink(page.flash, invitation.email, i18n.t("users:index.itSOnIts")),
        },
    );
}

function revokeInvitation(invitation: Invitation, platform: boolean) {
    const params = { path: { user_creation_request: invitation.id } };

    confirm({
        title: i18n.t("users:index.revokeTheInvitationTo", { email: invitation.email }),
        children: i18n.t("users:index.itsLinkStopsWorking"),
        labels: { confirm: i18n.t("users:index.revoke"), cancel: i18n.t("users:index.cancel") },
        confirmProps: { color: "red" },
        onConfirm: () =>
            router.delete(
                platform
                    ? url.DELETE("/platform/invitations/{user_creation_request}", { params })
                    : url.DELETE("/user-creation-requests/{user_creation_request}", { params }),
                { preserveScroll: true },
            ),
    });
}

/** Invitations waiting to be accepted, to send again or revoke; `platform` on the platform's pages. */
export default function Invitations({
    invitations,
    platform = false,
}: {
    /** `organization` is shown instead of the email where every invitation is the same person's. */
    invitations: (Invitation & { organization?: string })[];
    platform?: boolean;
}) {
    const { t } = useTranslation("users");

    if (invitations.length === 0) return null;

    return (
        <Paper withBorder radius="sm" p="md">
            <Stack gap="sm">
                <Text fw={500} size="sm">
                    {t("index.invitedNotYetJoined")}
                </Text>
                {invitations.map((invitation) => (
                    <Group key={invitation.id} justify="space-between" wrap="wrap" gap="xs">
                        <Stack gap={0}>
                            <Group gap="xs">
                                <Text size="sm">{invitation.organization ?? invitation.email}</Text>
                                {invitation.access !== "member" && (
                                    <Badge size="sm" variant="light">
                                        {invitation.access === "admin"
                                            ? t("index.asAdmin")
                                            : t("index.withFormerAccess")}
                                    </Badge>
                                )}
                            </Group>
                            <Text size="xs" c="dimmed">
                                {t("index.invitedLinkWorksUntil", {
                                    invitedAt: formatDate(invitation.invited_at),
                                    expiresAt: formatDate(invitation.expires_at),
                                })}
                            </Text>
                        </Stack>
                        <Group gap="xs">
                            <Button
                                size="xs"
                                variant="default"
                                leftSection={<IconMailForward size={14} />}
                                onClick={() => resendInvitation(invitation, platform)}
                            >
                                {t("index.resend")}
                            </Button>
                            <Button
                                size="xs"
                                variant="subtle"
                                color="red"
                                leftSection={<IconMailOff size={14} />}
                                onClick={() => revokeInvitation(invitation, platform)}
                            >
                                {t("index.revoke")}
                            </Button>
                        </Group>
                    </Group>
                ))}
            </Stack>
        </Paper>
    );
}
