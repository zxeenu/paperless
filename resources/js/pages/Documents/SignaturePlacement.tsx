import { router } from "@inertiajs/react";
import {
    Alert,
    Badge,
    Box,
    Button,
    Center,
    Group,
    Loader,
    Paper,
    Stack,
    Text,
    ThemeIcon,
    Title,
} from "@mantine/core";
import { IconArrowLeft, IconCheck, IconFileText, IconUsers } from "@tabler/icons-react";
import { lazy, Suspense, useEffect, useMemo, useState } from "react";
import type {
    WorkflowDocument,
    WorkflowLevel,
    WorkflowSignatory,
} from "@/components/ElectronicSignatureWorkflowBuilder";
import type { SignatureField } from "@/components/PdfSignaturePlacement";
import SignatureWorkflowSidebar from "@/components/SignatureWorkflowSidebar";

const PdfSignaturePlacement = lazy(() => import("@/components/PdfSignaturePlacement"));

interface SignaturePlacementPageProps {
    document: WorkflowDocument;
}

interface StoredPlacementDraft {
    workflowName: string;
    levels: WorkflowLevel[];
    signatories: WorkflowSignatory[];
    fields: SignatureField[];
    selectedSignatory: string | null;
}

function storageKey(documentId: string | number) {
    return `paperless:signature-workflow-draft:${documentId}`;
}

function readDraft(documentId: string | number): StoredPlacementDraft | null {
    if (typeof window === "undefined") return null;

    try {
        const raw = window.sessionStorage.getItem(storageKey(documentId));
        if (!raw) return null;

        const parsed = JSON.parse(raw) as StoredPlacementDraft;
        if (
            typeof parsed.workflowName !== "string" ||
            !Array.isArray(parsed.levels) ||
            !Array.isArray(parsed.signatories)
        ) {
            return null;
        }

        return {
            workflowName: parsed.workflowName,
            levels: parsed.levels,
            signatories: parsed.signatories,
            fields: Array.isArray(parsed.fields) ? parsed.fields : [],
            selectedSignatory: parsed.selectedSignatory ?? parsed.signatories[0]?.id ?? null,
        };
    } catch {
        return null;
    }
}

export default function SignaturePlacementPage({ document }: SignaturePlacementPageProps) {
    const [draft] = useState(() => readDraft(document.id));
    const [fields, setFields] = useState<SignatureField[]>(draft?.fields ?? []);
    const [selectedSignatory, setSelectedSignatory] = useState<string | null>(
        draft?.selectedSignatory ?? draft?.signatories[0]?.id ?? null,
    );
    const [saved, setSaved] = useState(false);

    const signatories = useMemo(() => draft?.signatories ?? [], [draft]);

    const assignedSignatories = useMemo(
        () =>
            signatories.filter((person) => fields.some((field) => field.signatoryId === person.id)),
        [fields, signatories],
    );

    const completedLevels = useMemo(
        () =>
            (draft?.levels ?? []).filter(
                (level) =>
                    level.signatories.length > 0 &&
                    level.signatories.every((id) =>
                        fields.some((field) => field.signatoryId === id),
                    ),
            ),
        [draft, fields],
    );

    const allPlacementComplete =
        signatories.length > 0 && assignedSignatories.length === signatories.length;

    useEffect(() => {
        if (!draft) return;

        const nextDraft: StoredPlacementDraft = {
            workflowName: draft.workflowName,
            levels: draft.levels,
            signatories: draft.signatories,
            fields,
            selectedSignatory,
        };

        window.sessionStorage.setItem(storageKey(document.id), JSON.stringify(nextDraft));
        setSaved(false);
    }, [document.id, draft, fields, selectedSignatory]);

    function saveDraft() {
        if (!draft) return;

        window.sessionStorage.setItem(
            storageKey(document.id),
            JSON.stringify({
                workflowName: draft.workflowName,
                levels: draft.levels,
                signatories: draft.signatories,
                fields,
                selectedSignatory,
            } satisfies StoredPlacementDraft),
        );
        setSaved(true);
    }

    function returnToDocuments() {
        router.visit("/documents");
    }

    if (!draft) {
        return (
            <Stack gap="md">
                <Alert color="yellow" title="Workflow draft not found">
                    This placement session has expired or was opened directly. Return to Documents
                    and configure the workflow again.
                </Alert>
                <Button
                    leftSection={<IconArrowLeft size={16} />}
                    variant="default"
                    onClick={returnToDocuments}
                    w="fit-content"
                >
                    Back to documents
                </Button>
            </Stack>
        );
    }

    return (
        <Stack gap="md">
            <Group justify="space-between" align="flex-start">
                <Group gap="sm" align="flex-start" wrap="nowrap">
                    <ThemeIcon variant="light" size="xl" radius="md">
                        <IconFileText size={20} />
                    </ThemeIcon>
                    <Box style={{ minWidth: 0 }}>
                        <Title order={2}>Place signature fields</Title>
                        <Text size="sm" c="dimmed" lineClamp={1}>
                            {draft.workflowName} · {document.original_filename}
                        </Text>
                    </Box>
                </Group>
                <Badge color={saved ? "green" : "blue"} variant="light">
                    {saved ? "Draft saved" : "Changes saved locally"}
                </Badge>
            </Group>

            <Paper withBorder radius="sm" p="sm">
                <Group justify="space-between" align="center">
                    <Group gap="xs">
                        <ThemeIcon variant="light" size="lg">
                            <IconUsers size={17} />
                        </ThemeIcon>
                        <Box>
                            <Text size="sm" fw={600}>
                                Signature placement
                            </Text>
                            <Text size="xs" c="dimmed">
                                Choose a person in the sidebar. Use Add box for the current page or
                                All pages to repeat the same placement across every page. Select
                                mode lets you move, resize and delete fields. You can remove all
                                boxes for a person from their sidebar row.
                            </Text>
                        </Box>
                    </Group>
                    <Group gap="xs">
                        <Badge variant="light">
                            {assignedSignatories.length}/{signatories.length} people
                        </Badge>
                        <Badge
                            variant="light"
                            color={completedLevels.length === draft.levels.length ? "teal" : "gray"}
                        >
                            {completedLevels.length}/{draft.levels.length} levels
                        </Badge>
                    </Group>
                </Group>
            </Paper>

            <Box
                style={{
                    display: "flex",
                    alignItems: "flex-start",
                    gap: 16,
                    flexWrap: "wrap",
                }}
            >
                <SignatureWorkflowSidebar
                    levels={draft.levels}
                    signatories={signatories}
                    fields={fields}
                    selectedSignatory={selectedSignatory}
                    onSelectSignatory={setSelectedSignatory}
                    onRemoveSignatoryFields={(signatoryId) => {
                        const person = signatories.find((item) => item.id === signatoryId);
                        const count = fields.filter(
                            (field) => field.signatoryId === signatoryId,
                        ).length;
                        if (count === 0 || !person) return;
                        if (
                            !window.confirm(
                                `Remove all ${count} signature box${count === 1 ? "" : "es"} for ${person.name}?`,
                            )
                        )
                            return;
                        setFields((current) =>
                            current.filter((field) => field.signatoryId !== signatoryId),
                        );
                    }}
                />

                <Box style={{ flex: "1 1 560px", minWidth: 0 }}>
                    <Suspense
                        fallback={
                            <Center mih={360}>
                                <Loader size="sm" />
                            </Center>
                        }
                    >
                        <PdfSignaturePlacement
                            documentId={document.id}
                            filename={document.original_filename}
                            signatories={signatories.map(({ id, name }) => ({ id, name }))}
                            fields={fields}
                            onFieldsChange={setFields}
                            selectedSignatory={selectedSignatory}
                            onSelectedSignatoryChange={setSelectedSignatory}
                        />
                    </Suspense>
                </Box>
            </Box>

            {allPlacementComplete && (
                <Alert color="teal" title="All signatories have signature boxes">
                    Every person in the workflow has at least one assigned box. You can save the
                    placement draft now.
                </Alert>
            )}

            <Group justify="space-between">
                <Button
                    variant="default"
                    leftSection={<IconArrowLeft size={16} />}
                    onClick={returnToDocuments}
                >
                    Back to documents
                </Button>
                <Group gap="sm">
                    <Button
                        color="green"
                        leftSection={<IconCheck size={16} />}
                        disabled={!allPlacementComplete}
                        onClick={saveDraft}
                    >
                        Save placement
                    </Button>
                </Group>
            </Group>
        </Stack>
    );
}
