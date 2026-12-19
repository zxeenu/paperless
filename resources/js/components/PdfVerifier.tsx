import { Button, Code, FileInput, Group, Stack, Text, TextInput } from "@mantine/core";
import { IconFileTypePdf, IconShieldSearch } from "@tabler/icons-react";
import { type CSSProperties, type FormEvent, type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";

/** The file's SHA-256 in lowercase hex, worked out in the browser: the file isn't sent anywhere. */
export async function sha256Of(file: File): Promise<string> {
    const digest = await crypto.subtle.digest("SHA-256", await file.arrayBuffer());
    return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join(
        "",
    );
}

const SHA256 = /^[0-9a-f]{64}$/;

/**
 * Checks a PDF, or a SHA-256 pasted in, with `check`, and shows `children` with its answer. Only
 * the hash leaves the browser.
 */
export default function PdfVerifier<Result>({
    check,
    children,
    buttonStyle,
}: {
    check: (sha256: string) => Promise<Result>;
    children: (result: Result) => ReactNode;
    /** Styles the Check button, as the public pages' brand does. */
    buttonStyle?: CSSProperties;
}) {
    const { t } = useTranslation("public");
    const [file, setFile] = useState<File | null>(null);
    const [typed, setTyped] = useState("");
    const [checked, setChecked] = useState<{ sha256: string; result: Result } | null>(null);
    const [error, setError] = useState<string | null>(null);
    const [checking, setChecking] = useState(false);

    async function run(sha256: string) {
        setChecking(true);
        setError(null);
        try {
            setChecked({ sha256, result: await check(sha256) });
        } catch (reason) {
            setChecked(null);
            setError(reason instanceof Error ? reason.message : t("pdfVerifier.couldNotCheck"));
        } finally {
            setChecking(false);
        }
    }

    async function choose(chosen: File | null) {
        setFile(chosen);
        setTyped("");
        setChecked(null);
        if (!chosen) return;
        if (!globalThis.crypto?.subtle) {
            setError(t("pdfVerifier.browserCantHash"));
            return;
        }
        await run(await sha256Of(chosen));
    }

    function submit(event: FormEvent) {
        event.preventDefault();
        const sha256 = typed.trim().toLowerCase();
        if (!SHA256.test(sha256)) {
            setError(t("pdfVerifier.notASha256"));
            return;
        }
        setFile(null);
        void run(sha256);
    }

    return (
        <Stack gap="md">
            <FileInput
                label={t("pdfVerifier.pdf")}
                description={t("pdfVerifier.staysOnYourDevice")}
                placeholder={t("pdfVerifier.chooseAPdf")}
                accept="application/pdf"
                leftSection={<IconFileTypePdf size={16} />}
                value={file}
                onChange={choose}
                clearable
                disabled={checking}
            />

            <form onSubmit={submit}>
                <Group align="flex-end" gap="xs" wrap="nowrap">
                    <TextInput
                        label={t("pdfVerifier.orPasteItsSha256")}
                        placeholder={t("pdfVerifier.sha256Placeholder")}
                        value={typed}
                        onChange={(event) => setTyped(event.currentTarget.value)}
                        ff="monospace"
                        style={{ flex: 1 }}
                        dir="ltr"
                    />
                    <Button
                        type="submit"
                        variant={buttonStyle ? "filled" : "light"}
                        radius={buttonStyle ? "xl" : undefined}
                        style={buttonStyle}
                        leftSection={<IconShieldSearch size={16} />}
                        loading={checking}
                    >
                        {t("pdfVerifier.check")}
                    </Button>
                </Group>
            </form>

            {error && (
                <Text size="sm" c="red">
                    {error}
                </Text>
            )}

            {checked && (
                <Stack gap="xs">
                    {children(checked.result)}
                    <Text size="xs" c="dimmed">
                        {t("pdfVerifier.sha256")}{" "}
                        <Code dir="ltr" style={{ wordBreak: "break-all" }}>
                            {checked.sha256}
                        </Code>
                    </Text>
                </Stack>
            )}
        </Stack>
    );
}
