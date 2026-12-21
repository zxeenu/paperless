import { Link } from "@inertiajs/react";
import { Button, Center, Divider, Group, Stack, Text, Title } from "@mantine/core";
import { IconArrowLeft } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import { url } from "@/lib/url";

interface Props {
    error: {
        status: number;
        message: string;
    };
}

/** The statuses whose message, when the server gives no reason of its own, is said in the page's language. */
const STATUS_MESSAGES = {
    403: "errors.forbidden",
    404: "errors.notFound",
    409: "errors.conflict",
    419: "errors.expired",
    429: "errors.tooManyRequests",
    500: "errors.serverError",
    503: "errors.unavailable",
} as const;

/** The HTTP reason phrases the server sends when a refusal has no message of its own. */
const REASON_PHRASES = new Set([
    "Forbidden", // i18n-ignore: matched against the server, never shown
    "Not Found", // i18n-ignore: matched against the server, never shown
    "Conflict", // i18n-ignore: matched against the server, never shown
    "Page Expired", // i18n-ignore: matched against the server, never shown
    "Too Many Requests", // i18n-ignore: matched against the server, never shown
    "Internal Server Error", // i18n-ignore: matched against the server, never shown
    "Server Error", // i18n-ignore: matched against the server, never shown
    "Service Unavailable", // i18n-ignore: matched against the server, never shown
]);

export default function Error({ error }: Props) {
    const { t } = useTranslation();
    const key = STATUS_MESSAGES[error.status as keyof typeof STATUS_MESSAGES];
    const message =
        key && (!error.message || REASON_PHRASES.has(error.message)) ? t(key) : error.message;

    return (
        <Center mih="100vh" px="md">
            <Stack align="center" gap="lg">
                <Group gap="md" wrap="nowrap">
                    <Title order={2} fw={600}>
                        {error.status}
                    </Title>
                    <Divider orientation="vertical" />
                    <Text c="dimmed" maw={420}>
                        {message}
                    </Text>
                </Group>
                <Button
                    component={Link}
                    href={url.GET("/dashboard")}
                    variant="default"
                    leftSection={<IconArrowLeft size={16} />}
                >
                    {t("errors.back")}
                </Button>
            </Stack>
        </Center>
    );
}
