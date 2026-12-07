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
import { lazy, Suspense, useMemo, useState } from "react";
import type {
    WorkflowLevel,
    WorkflowSignatory,
} from "@/components/ElectronicSignatureWorkflowBuilder";
import type { SignatureField } from "@/components/PdfSignaturePlacement";
import SignatureWorkflowSidebar from "@/components/SignatureWorkflowSidebar";
import { api } from "@/lib/api";
import type { components } from "@/types/api";

const PdfSignaturePlacement = lazy(() => import("@/components/PdfSignaturePlacement"));

type PageProps = components["schemas"]["SignaturePlacementPageProps"];
type PlacementField = components["schemas"]["PlacementField"];

export default function SignaturePlacementPage({
    workflow,
    document,
    levels: placementLevels,
    fields: savedFields,
}: PageProps) {
    // The placement UI identifies people by user; the server stores boxes per participant.
    // Each user appears in a workflow once, so the two map one to one.
    const participants = useMemo(
        () => placementLevels.flatMap((level) => level.participants),
        [placementLevels],
    );

    const signatories: WorkflowSignatory[] = useMemo(
        () => participants.map(({ user_id, name, email }) => ({ id: user_id, name, email })),
        [participants],
    );

    const levels: WorkflowLevel[] = useMemo(
        () =>
            placementLevels.map((level) => ({
                id: level.id,
                name: level.name,
                signatories: level.participants.map((participant) => participant.user_id),
            })),
        [placementLevels],
    );

    function toSignatureFields(placed: PlacementField[]): SignatureField[] {
        return placed.flatMap((field) => {
            const participant = participants.find((item) => item.id === field.participant_id);

            if (!participant) return [];

            return [
                {
                    id: field.id,
                    signatoryId: participant.user_id,
                    page: field.page,
                    x: field.x,
                    y: field.y,
                    width: field.width,
                    height: field.height,
                    rotation: field.rotation,
                },
            ];
        });
    }

    const [fields, setFieldsState] = useState<SignatureField[]>(() =>
        toSignatureFields(savedFields),
    );
    const [selectedSignatory, setSelectedSignatory] = useState<string | null>(
        signatories[0]?.id ?? null,
    );
    const [dirty, setDirty] = useState(false);
    const [saving, setSaving] = useState(false);
    const [saveError, setSaveError] = useState<string | null>(null);

    function setFields(next: SignatureField[] | ((current: SignatureField[]) => SignatureField[])) {
        setFieldsState(next);
        setDirty(true);
    }

    const assignedSignatories = useMemo(
        () =>
            signatories.filter((person) => fields.some((field) => field.signatoryId === person.id)),
        [fields, signatories],
    );

    const completedLevels = useMemo(
        () =>
            levels.filter(
                (level) =>
                    level.signatories.length > 0 &&
                    level.signatories.every((id) =>
                        fields.some((field) => field.signatoryId === id),
                    ),
            ),
        [levels, fields],
    );

    const allPlacementComplete =
        signatories.length > 0 && assignedSignatories.length === signatories.length;

    async function savePlacement() {
        setSaving(true);
        setSaveError(null);

        try {
            const { data, error } = await api.PUT("/workflows/{document_workflow}/fields", {
                params: { path: { document_workflow: workflow.id } },
                headers: {
                    Accept: "application/json",
                    "X-Requested-With": "XMLHttpRequest",
                },
                body: {
                    fields: fields.flatMap((field) => {
                        const participant = participants.find(
                            (item) => item.user_id === field.signatoryId,
                        );

                        if (!participant) return [];

                        return [
                            {
                                participant_id: participant.id,
                                page: field.page,
                                x: field.x,
                                y: field.y,
                                width: field.width,
                                height: field.height,
                                rotation: Math.round(field.rotation),
                            },
                        ];
                    }),
                },
            });

            if (error || !data) {
                throw new Error(error?.message ?? "Could not save the placement.");
            }

            setFieldsState(toSignatureFields(data.fields));
            setDirty(false);
        } catch (caught) {
            setSaveError(
                caught instanceof Error ? caught.message : "Could not save the placement.",
            );
        } finally {
            setSaving(false);
        }
    }

    function returnToDocuments() {
        if (dirty && !window.confirm("You have unsaved placement changes. Leave anyway?")) return;

        router.visit("/documents");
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
                            {workflow.name} · {document.original_filename}
                        </Text>
                    </Box>
                </Group>
                <Badge color={dirty ? "yellow" : "green"} variant="light">
                    {dirty ? "Unsaved changes" : "Saved"}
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
                                Choose a signatory in the sidebar, then use Place on page for the
                                current page or Place on all pages to repeat a box on every page.
                                Select mode lets you move, resize and delete boxes. Right-click the
                                document for quick actions, or remove all of a signatory's boxes
                                from their row in the sidebar.
                            </Text>
                        </Box>
                    </Group>
                    <Group gap="xs">
                        <Badge variant="light">
                            {assignedSignatories.length}/{signatories.length} people
                        </Badge>
                        <Badge
                            variant="light"
                            color={completedLevels.length === levels.length ? "teal" : "gray"}
                        >
                            {completedLevels.length}/{levels.length} levels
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
                    levels={levels}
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
                    Every person in the workflow has at least one assigned box.
                </Alert>
            )}

            {saveError && (
                <Alert color="red" title="Placement not saved">
                    {saveError}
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
                        disabled={!dirty}
                        loading={saving}
                        onClick={savePlacement}
                    >
                        Save placement
                    </Button>
                </Group>
            </Group>
        </Stack>
    );
}
