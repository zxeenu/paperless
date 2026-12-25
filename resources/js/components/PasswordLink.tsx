import { router } from "@inertiajs/react";
import {
    ActionIcon,
    Button,
    CopyButton,
    Group,
    Stack,
    Text,
    TextInput,
    Tooltip,
} from "@mantine/core";
import { modals } from "@mantine/modals";
import { IconCheck, IconCopy } from "@tabler/icons-react";

import { useTranslation } from "react-i18next";
import i18n from "@/i18n";
import { confirm } from "@/lib/confirm";
import { url } from "@/lib/url";

const PASSWORD_LINK_NOTE = i18n.t("users:passwordLink.itWorksOnceAnyone");

/** A password or invitation link that was just emailed, to hand over directly too. */
export function PasswordLink({
    message,
    link,
    onDone,
    note = PASSWORD_LINK_NOTE,
}: {
    message: string;
    link: string;
    onDone: () => void;
    note?: string;
}) {
    const { t } = useTranslation("users");

    return (
        <Stack gap="md">
            <Text size="sm">{message}</Text>
            <TextInput
                readOnly
                value={link}
                onFocus={(event) => event.currentTarget.select()}
                aria-label={t("passwordLink.link")}
                styles={{ input: { fontFamily: "var(--mantine-font-family-monospace)" } }}
                rightSection={
                    <CopyButton value={link} timeout={2000}>
                        {({ copied, copy }) => (
                            <Tooltip
                                label={
                                    copied ? t("passwordLink.copied") : t("passwordLink.copyLink")
                                }
                                withArrow
                            >
                                <ActionIcon
                                    variant="subtle"
                                    color={copied ? "teal" : "gray"}
                                    onClick={copy}
                                    aria-label={t("passwordLink.copyLink")}
                                >
                                    {copied ? <IconCheck size={16} /> : <IconCopy size={16} />}
                                </ActionIcon>
                            </Tooltip>
                        )}
                    </CopyButton>
                }
            />
            <Text size="xs" c="dimmed">
                {note}
            </Text>
            <Group justify="flex-end">
                <Button onClick={onDone}>{t("passwordLink.done")}</Button>
            </Group>
        </Stack>
    );
}

/** Opens the password link a reset action returned, if it returned one. */
export function showPasswordLink(
    flash: Record<string, unknown>,
    user: { name: string; email: string },
    message = i18n.t("users:passwordLink.itSOnIts", { email: user.email }),
) {
    const link = flash.password_reset_link;
    if (typeof link !== "string") return;

    const id = modals.open({
        title: i18n.t("users:passwordLink.passwordResetLinkFor", { name: user.name }),
        children: <PasswordLink message={message} link={link} onDone={() => modals.close(id)} />,
    });
}

/** Asks, then makes a password link without emailing it, and shows it to copy. */
export function createPasswordLink(path: string, user: { name: string; email: string }) {
    confirm({
        title: i18n.t("users:passwordLink.createAPasswordReset", { name: user.name }),
        children: i18n.t("users:passwordLink.nothingIsEmailedYou"),
        labels: {
            confirm: i18n.t("users:passwordLink.createLink"),
            cancel: i18n.t("users:passwordLink.cancel"),
        },
        onConfirm: () =>
            router.post(
                path,
                {},
                {
                    preserveScroll: true,
                    onSuccess: (page) =>
                        showPasswordLink(
                            page.flash,
                            user,
                            i18n.t("users:passwordLink.sendThisToHowever", { name: user.name }),
                        ),
                },
            ),
    });
}

/** Asks a platform admin to confirm, then emails `user` a link to set a new password and shows it too. */
export function sendPlatformPasswordReset(user: { id: string; name: string; email: string }) {
    confirm({
        title: i18n.t("platform:show.sendAPasswordReset", { name: user.name }),
        children: i18n.t("platform:show.weLlEmailA", { email: user.email }),
        labels: {
            confirm: i18n.t("platform:show.sendLink"),
            cancel: i18n.t("platform:show.cancel"),
        },
        onConfirm: () =>
            router.post(
                url.POST("/platform/users/{user}/password-reset", {
                    params: { path: { user: user.id } },
                }),
                {},
                { preserveScroll: true, onSuccess: (page) => showPasswordLink(page.flash, user) },
            ),
    });
}
