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

const PASSWORD_LINK_NOTE =
    "It works once. Anyone with it can choose this account's password, so send it only to them.";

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
    return (
        <Stack gap="md">
            <Text size="sm">{message}</Text>
            <TextInput
                readOnly
                value={link}
                onFocus={(event) => event.currentTarget.select()}
                aria-label="Link"
                styles={{ input: { fontFamily: "var(--mantine-font-family-monospace)" } }}
                rightSection={
                    <CopyButton value={link} timeout={2000}>
                        {({ copied, copy }) => (
                            <Tooltip label={copied ? "Copied" : "Copy link"} withArrow>
                                <ActionIcon
                                    variant="subtle"
                                    color={copied ? "teal" : "gray"}
                                    onClick={copy}
                                    aria-label="Copy link"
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
                <Button onClick={onDone}>Done</Button>
            </Group>
        </Stack>
    );
}

/** Opens the password link a reset action returned, if it returned one. */
export function showPasswordLink(
    flash: Record<string, unknown>,
    user: { name: string; email: string },
    message = `It's on its way to ${user.email}. You can also share it yourself:`,
) {
    const link = flash.password_reset_link;
    if (typeof link !== "string") return;

    const id = modals.open({
        title: `Password reset link for ${user.name}`,
        children: <PasswordLink message={message} link={link} onDone={() => modals.close(id)} />,
    });
}

/** Asks, then makes a password link without emailing it, and shows it to copy. */
export function createPasswordLink(path: string, user: { name: string; email: string }) {
    modals.openConfirmModal({
        title: `Create a password reset link for ${user.name}?`,
        children:
            "Nothing is emailed: you get a link to send them yourself. Any earlier link they were sent stops working.",
        labels: { confirm: "Create link", cancel: "Cancel" },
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
                            `Send this to ${user.name} however suits you. It hasn't been emailed.`,
                        ),
                },
            ),
    });
}
