import {
    Button,
    Code,
    Divider,
    FileButton,
    Group,
    Loader,
    Stack,
    Text,
    TextInput,
    ThemeIcon,
} from "@mantine/core";
import { IconFileTypePdf, IconShieldSearch, IconUpload } from "@tabler/icons-react";
import { type FormEvent, type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { ghostButton, green, solidButton } from "@/components/Brand";
import FileDropZone from "@/components/FileDropZone";
import { formatBytes } from "@/lib/format";
import { type FileSeal, readSeal, sha256Hex } from "@/lib/seal";
import type { components } from "@/types/api";

const SHA256 = /^[0-9a-f]{64}$/;

function isPdf(file: File): boolean {
    return file.type === "application/pdf" || file.name.toLowerCase().endsWith(".pdf");
}

/** The landing page's palette for the drop zone, where `brandPalette` is set above. */
const brandDrop = {
    border: "var(--landing-border)",
    active: "#668b5b",
    activeBackground: "var(--landing-soft)",
};

/**
 * Checks a PDF, or a SHA-256 pasted in, with `check`, and shows `children` with its answer. Only
 * the hash leaves the browser. `children` also gets what the file's own seal says, for a file
 * Paperless has no record of; a pasted hash has none.
 */
export default function PdfVerifier<Result>({
    check,
    children,
    brand = false,
}: {
    check: (sha256: string) => Promise<Result>;
    children: (result: Result, seal: FileSeal | null) => ReactNode;
    /** In the public pages' palette, which `brandPalette` sets above, rather than the app's theme. */
    brand?: boolean;
}) {
    const { t } = useTranslation("public");
    const [file, setFile] = useState<File | null>(null);
    const [typed, setTyped] = useState("");
    const [checked, setChecked] = useState<{
        sha256: string;
        result: Result;
        seal: FileSeal | null;
    } | null>(null);
    const [error, setError] = useState<string | null>(null);
    const [checking, setChecking] = useState(false);

    async function run(sha256: string, seal: FileSeal | null = null) {
        setChecking(true);
        setError(null);
        try {
            setChecked({ sha256, seal, result: await check(sha256) });
        } catch (reason) {
            setChecked(null);
            setError(reason instanceof Error ? reason.message : t("pdfVerifier.couldNotCheck"));
        } finally {
            setChecking(false);
        }
    }

    async function choose(chosen: File | null) {
        setTyped("");
        setChecked(null);
        setError(null);
        if (chosen && !isPdf(chosen)) {
            setFile(null);
            setError(t("pdfVerifier.notAPdf", { name: chosen.name }));
            return;
        }
        setFile(chosen);
        if (!chosen) return;
        if (!globalThis.crypto?.subtle) {
            setError(t("pdfVerifier.browserCantHash"));
            return;
        }
        let bytes: ArrayBuffer;
        try {
            bytes = await chosen.arrayBuffer();
        } catch {
            setError(t("pdfVerifier.couldNotCheck"));
            return;
        }
        await run(await sha256Hex(bytes), await readSeal(bytes));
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
            <FileDropZone
                onFiles={([dropped]) => void choose(dropped)}
                onRefuse={setError}
                disabled={checking}
                colors={brand ? brandDrop : undefined}
                p="xl"
                style={{
                    borderRadius: brand ? 20 : undefined,
                    background: brand ? "var(--landing-card-inner)" : undefined,
                }}
            >
                {(dragging) => (
                    <Stack align="center" justify="center" gap="sm" ta="center" mih={260} py="md">
                        <ThemeIcon
                            size={64}
                            radius={brand ? 999 : "xl"}
                            variant={brand ? "filled" : "light"}
                            style={
                                brand
                                    ? {
                                          background: dragging ? green : "var(--landing-soft)",
                                          color: dragging ? "#18231f" : "var(--landing-ink)",
                                          transition: "background 150ms, transform 150ms",
                                          transform: dragging ? "scale(1.08)" : undefined,
                                      }
                                    : undefined
                            }
                        >
                            {checking ? (
                                <Loader size={26} color="currentColor" />
                            ) : file ? (
                                <IconFileTypePdf size={30} />
                            ) : (
                                <IconUpload size={28} />
                            )}
                        </ThemeIcon>

                        {file ? (
                            <Stack gap={2} maw="100%">
                                <Text fw={650} style={{ wordBreak: "break-all" }}>
                                    {file.name}
                                </Text>
                                <Text size="sm" c="dimmed">
                                    {formatBytes(file.size)}
                                </Text>
                            </Stack>
                        ) : (
                            <Text fw={650} size="lg">
                                {dragging ? t("pdfVerifier.letGo") : t("pdfVerifier.dropAPdf")}
                            </Text>
                        )}

                        <FileButton
                            onChange={(chosen) => void choose(chosen)}
                            accept="application/pdf"
                        >
                            {(props) => (
                                <Button
                                    {...props}
                                    variant={brand ? "subtle" : "light"}
                                    radius={brand ? "xl" : undefined}
                                    style={brand ? ghostButton : undefined}
                                    disabled={checking}
                                >
                                    {file
                                        ? t("pdfVerifier.chooseAnother")
                                        : t("pdfVerifier.chooseAPdf")}
                                </Button>
                            )}
                        </FileButton>

                        <Text size="xs" c="dimmed" maw={360}>
                            {t("pdfVerifier.staysOnYourDevice")}
                        </Text>
                    </Stack>
                )}
            </FileDropZone>

            <Divider label={t("pdfVerifier.or")} labelPosition="center" />

            <form onSubmit={submit}>
                <Group align="flex-end" gap="xs" wrap="nowrap">
                    <TextInput
                        label={t("pdfVerifier.pasteItsSha256")}
                        placeholder={t("pdfVerifier.sha256Placeholder")}
                        value={typed}
                        onChange={(event) => setTyped(event.currentTarget.value)}
                        ff="monospace"
                        style={{ flex: 1 }}
                        classNames={{ input: "ltr-field" }}
                    />
                    <Button
                        type="submit"
                        variant={brand ? "filled" : "light"}
                        radius={brand ? "xl" : undefined}
                        style={brand ? solidButton : undefined}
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
                    {children(checked.result, checked.seal)}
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

/** Whose seal a signed copy carries, under the answer. */
export function SealDetails({ seal }: { seal: components["schemas"]["SealMatch"] }) {
    const { t } = useTranslation("public");

    return (
        <Text size="xs" c="dimmed">
            {t("pdfVerifier.sealedBy", { signer: seal.signer })}{" "}
            <Code dir="ltr" style={{ wordBreak: "break-all" }}>
                {seal.certificate_sha256}
            </Code>
        </Text>
    );
}
