import {
    Alert,
    Anchor,
    Box,
    Code,
    Group,
    Loader,
    Modal,
    Paper,
    SegmentedControl,
    Stack,
    Tabs,
    Text,
} from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import { Fragment, type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { CHANNEL_NAMES } from "@/components/NotificationSettingsGrid";
import { api, JSON_HEADERS } from "@/lib/api";
import type { components } from "@/types/api";

type NotificationType = components["schemas"]["NotificationType"];
type Preview = components["schemas"]["NotificationPreview"];
type Scope = "platform" | "organization";

async function fetchPreviews(scope: Scope, type: NotificationType) {
    const init = { params: { path: { type } }, headers: JSON_HEADERS };
    const { data, error } =
        scope === "platform"
            ? await api.GET("/platform/notification-previews/{type}", init)
            : await api.GET("/organization/notification-previews/{type}", init);
    if (error || !data) throw new Error("preview");
    return data;
}

/**
 * Telegram's HTML has only bold text and links, which the server writes and escapes; anything
 * else is shown as its text, so nothing from it reaches the page as markup.
 */
function telegramNodes(html: string): ReactNode[] {
    const document = new DOMParser().parseFromString(`<body>${html}</body>`, "text/html");
    const lines = (text: string, key: string) =>
        text.split("\n").map((line, index) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: the lines of one text never reorder
            <Fragment key={`${key}-${index}`}>
                {index > 0 && <br />}
                {line}
            </Fragment>
        ));

    return [...document.body.childNodes].map((node, index) => {
        const key = String(index);
        if (node instanceof HTMLElement && node.tagName === "B") {
            return <b key={key}>{lines(node.textContent ?? "", key)}</b>;
        }
        if (node instanceof HTMLAnchorElement && /^https?:/.test(node.href)) {
            return (
                <Anchor key={key} href={node.href} target="_blank" rel="noopener noreferrer">
                    {node.textContent}
                </Anchor>
            );
        }
        return <Fragment key={key}>{lines(node.textContent ?? "", key)}</Fragment>;
    });
}

function InApp({ preview }: { preview: Preview }) {
    return (
        <Paper withBorder radius="sm" p="sm" maw={420} dir={preview.rtl ? "rtl" : "ltr"}>
            <Group gap="xs" wrap="nowrap" align="flex-start">
                <Box
                    mt={6}
                    w={8}
                    h={8}
                    style={{
                        flexShrink: 0,
                        borderRadius: "50%",
                        background: "var(--mantine-primary-color-filled)",
                    }}
                />
                <Stack gap={2} style={{ minWidth: 0 }}>
                    <Text size="sm" fw={600}>
                        {preview.title}
                    </Text>
                    <Text size="xs" c="dimmed">
                        {preview.body}
                    </Text>
                </Stack>
            </Group>
        </Paper>
    );
}

function Email({ preview }: { preview: Preview }) {
    const { t } = useTranslation("notifications");
    const [format, setFormat] = useState<"html" | "text">("html");

    return (
        <Stack gap="sm">
            <Group justify="space-between" wrap="wrap" gap="xs">
                <Text size="sm" dir={preview.rtl ? "rtl" : "ltr"}>
                    <Text span c="dimmed" size="sm">
                        {t("preview.subject")}{" "}
                    </Text>
                    {preview.email_subject}
                </Text>
                <SegmentedControl
                    size="xs"
                    value={format}
                    onChange={(value) => setFormat(value as "html" | "text")}
                    data={[
                        { value: "html", label: t("preview.formatted") },
                        { value: "text", label: t("preview.plainText") },
                    ]}
                />
            </Group>
            {format === "html" ? (
                // A sandbox with no permissions: the email's HTML runs no script and can't reach the page.
                <Box
                    component="iframe"
                    title={preview.email_subject}
                    sandbox=""
                    srcDoc={preview.email_html}
                    w="100%"
                    h={560}
                    style={{
                        border: "1px solid var(--mantine-color-default-border)",
                        borderRadius: "var(--mantine-radius-sm)",
                        background: "white",
                    }}
                />
            ) : (
                <Code block dir={preview.rtl ? "rtl" : "ltr"} style={{ whiteSpace: "pre-wrap" }}>
                    {preview.email_text}
                </Code>
            )}
        </Stack>
    );
}

function Telegram({ preview }: { preview: Preview }) {
    return (
        <Paper
            radius="lg"
            p="sm"
            maw={420}
            bg="var(--mantine-color-blue-light)"
            dir={preview.rtl ? "rtl" : "ltr"}
            style={{ borderEndStartRadius: 4 }}
        >
            <Text size="sm" style={{ overflowWrap: "anywhere" }}>
                {telegramNodes(preview.telegram)}
            </Text>
        </Paper>
    );
}

function Previews({ scope, type }: { scope: Scope; type: NotificationType }) {
    const { t } = useTranslation("notifications");
    const query = useQuery({
        queryKey: ["notification-previews", scope, type],
        queryFn: () => fetchPreviews(scope, type),
    });
    const [language, setLanguage] = useState<string | null>(null);

    if (query.isPending) {
        return (
            <Group justify="center" py="xl">
                <Loader size="sm" />
            </Group>
        );
    }
    if (query.isError) {
        return <Alert color="red">{t("preview.couldntLoad")}</Alert>;
    }

    const { previews, channels } = query.data;
    const chosen = language ?? query.data.language;
    const preview = previews.find((candidate) => candidate.language === chosen) ?? previews[0];

    return (
        <Stack gap="md">
            <Text size="sm" c="dimmed">
                {t("preview.explanation")}
            </Text>
            {previews.length > 1 && (
                <SegmentedControl
                    value={preview.language}
                    onChange={setLanguage}
                    data={previews.map((candidate) => ({
                        value: candidate.language,
                        label: candidate.language_name,
                    }))}
                    style={{ alignSelf: "flex-start" }}
                />
            )}
            <Tabs defaultValue={channels[0]} keepMounted={false}>
                <Tabs.List>
                    {channels.map((channel) => (
                        <Tabs.Tab key={channel} value={channel}>
                            {t(CHANNEL_NAMES[channel])}
                        </Tabs.Tab>
                    ))}
                </Tabs.List>
                {channels.map((channel) => (
                    <Tabs.Panel key={channel} value={channel} pt="md">
                        {channel === "in_app" && <InApp preview={preview} />}
                        {channel === "email" && <Email preview={preview} />}
                        {channel === "telegram" && <Telegram preview={preview} />}
                    </Tabs.Panel>
                ))}
            </Tabs>
        </Stack>
    );
}

/** A notification type being previewed, with its label for the title. */
export type Previewing = { type: NotificationType; label: string };

/** One notification type as the inbox, an email and Telegram show it, in each language. */
export default function NotificationPreview({
    scope,
    preview,
    onClose,
}: {
    scope: Scope;
    /** The type being previewed, with its label for the title; null while closed. */
    preview: Previewing | null;
    onClose: () => void;
}) {
    const { t } = useTranslation("notifications");

    return (
        <Modal
            opened={preview !== null}
            onClose={onClose}
            size="xl"
            title={t("preview.title", { name: preview?.label ?? "" })}
        >
            {preview && <Previews scope={scope} type={preview.type} />}
        </Modal>
    );
}
