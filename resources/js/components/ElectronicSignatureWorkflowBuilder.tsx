import {
    ActionIcon,
    Alert,
    Avatar,
    Badge,
    Box,
    Button,
    Group,
    Loader,
    Paper,
    Select,
    SimpleGrid,
    Stack,
    Text,
    TextInput,
    ThemeIcon,
    Title,
    Tooltip,
} from "@mantine/core";
import { useDebouncedValue } from "@mantine/hooks";
import {
    IconArrowRight,
    IconFileText,
    IconPlus,
    IconTrash,
    IconUsers,
    IconX,
} from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { useEffect, useMemo, useState } from "react";
import DocumentId from "@/components/DocumentId";
import { api } from "@/lib/api";

export interface WorkflowDocument {
    id: string | number;
    original_filename: string;
}

export interface WorkflowSignatory {
    id: string;
    name: string;
    email: string;
}

export interface WorkflowLevel {
    id: string;
    name: string;
    signatories: string[];
}

export interface SignatureWorkflowDraft {
    document: WorkflowDocument;
    workflowName: string;
    levels: WorkflowLevel[];
    signatories: WorkflowSignatory[];
}

export interface WorkflowBuilderValues {
    workflowName: string;
    levels: WorkflowLevel[];
    signatories: WorkflowSignatory[];
}

interface ElectronicSignatureWorkflowBuilderProps {
    document: WorkflowDocument;
    /** A saved draft to edit; a new workflow starts from the defaults. */
    initial?: WorkflowBuilderValues;
    onContinue: (draft: SignatureWorkflowDraft) => Promise<void>;
}

const initialLevels: WorkflowLevel[] = [
    { id: "level-1", name: "Initial Approval", signatories: [] },
];

function getInitials(name: string) {
    return name
        .split(" ")
        .map((part) => part[0])
        .slice(0, 2)
        .join("");
}

export default function ElectronicSignatureWorkflowBuilder({
    document,
    initial,
    onContinue,
}: ElectronicSignatureWorkflowBuilderProps) {
    const [workflowName, setWorkflowName] = useState(
        initial?.workflowName ?? `${document.original_filename.replace(/\.pdf$/i, "")} - Approval`,
    );

    const [levels, setLevels] = useState<WorkflowLevel[]>(initial?.levels ?? initialLevels);
    const [users, setUsers] = useState<WorkflowSignatory[]>(initial?.signatories ?? []);
    const [search, setSearch] = useState("");
    const [submitting, setSubmitting] = useState(false);
    const [submitError, setSubmitError] = useState<string | null>(null);

    const [debouncedSearch] = useDebouncedValue(search.trim(), 250);

    const signatoriesQuery = useQuery({
        queryKey: ["eligible-signatories", debouncedSearch],
        queryFn: async () => {
            const { data, error } = await api.GET("/eligible-signatories", {
                params: {
                    query: {
                        search: debouncedSearch || undefined,
                        page: 1,
                    },
                },
                headers: {
                    Accept: "application/json",
                    "X-Requested-With": "XMLHttpRequest",
                },
            });

            if (error) {
                throw new Error(error.message);
            }

            if (!data) {
                throw new Error("Could not load eligible signatories.");
            }

            return data.signatories;
        },
        staleTime: 30_000,
        retry: 1,
    });

    // Preserve previously fetched users so assigned signatories remain
    // available even when subsequent searches return different results.
    useEffect(() => {
        if (!signatoriesQuery.data) return;

        setUsers((current) => {
            const merged = new Map(current.map((user) => [user.id, user]));

            for (const user of signatoriesQuery.data) {
                merged.set(user.id, user);
            }

            return Array.from(merged.values());
        });
    }, [signatoriesQuery.data]);

    const assignedSignatories = useMemo(
        () => levels.flatMap((level) => level.signatories),
        [levels],
    );

    const assignedUsers = users.filter((user) => assignedSignatories.includes(user.id));

    const availableUsers = (signatoriesQuery.data ?? [])
        .filter((user) => !assignedSignatories.includes(user.id))
        .map((user) => ({
            value: user.id,
            label: user.name,
            description: user.email,
        }));

    const canContinue =
        levels.length > 0 &&
        levels.every((level) => level.signatories.length > 0) &&
        Boolean(workflowName.trim());

    function addLevel() {
        setLevels((current) => [
            ...current,
            {
                id: `level-${crypto.randomUUID()}`,
                name: `Level ${current.length + 1}`,
                signatories: [],
            },
        ]);
    }

    function removeLevel(levelId: string) {
        setLevels((current) => current.filter((level) => level.id !== levelId));
    }

    function updateLevelName(levelId: string, name: string) {
        setLevels((current) =>
            current.map((level) => (level.id === levelId ? { ...level, name } : level)),
        );
    }

    function addSignatory(levelId: string, userId: string | null) {
        if (!userId || assignedSignatories.includes(userId)) return;

        setLevels((current) =>
            current.map((level) =>
                level.id === levelId
                    ? { ...level, signatories: [...level.signatories, userId] }
                    : level,
            ),
        );
    }

    function removeSignatory(levelId: string, userId: string) {
        setLevels((current) =>
            current.map((level) =>
                level.id === levelId
                    ? {
                          ...level,
                          signatories: level.signatories.filter((id) => id !== userId),
                      }
                    : level,
            ),
        );
    }

    function getUser(userId: string) {
        return users.find((user) => user.id === userId);
    }

    async function continueToPlacement() {
        setSubmitting(true);
        setSubmitError(null);

        try {
            await onContinue({
                document,
                workflowName,
                levels,
                signatories: assignedUsers,
            });
        } catch (caught) {
            setSubmitError(
                caught instanceof Error ? caught.message : "Could not save the workflow.",
            );
        } finally {
            setSubmitting(false);
        }
    }

    return (
        <Stack gap="lg">
            <Paper withBorder radius="sm" p="md">
                <Stack gap="md">
                    <Title order={4}>Workflow details</Title>

                    <TextInput
                        label="Workflow name"
                        placeholder="e.g. Purchase Agreement Approval"
                        value={workflowName}
                        onChange={(event) => setWorkflowName(event.currentTarget.value)}
                    />

                    <Box>
                        <Text size="sm" fw={500} mb={6}>
                            Document
                        </Text>

                        <Paper withBorder radius="sm" p="sm">
                            <Group gap="sm" wrap="nowrap">
                                <ThemeIcon variant="light" radius="sm">
                                    <IconFileText size={16} />
                                </ThemeIcon>

                                <Box style={{ minWidth: 0 }}>
                                    <Text size="sm" fw={500} lineClamp={1}>
                                        {document.original_filename}
                                    </Text>
                                    <DocumentId id={String(document.id)} />

                                    <Text size="xs" c="dimmed">
                                        Selected from your documents
                                    </Text>
                                </Box>
                            </Group>
                        </Paper>
                    </Box>
                </Stack>
            </Paper>

            <Stack gap="sm">
                <Group justify="space-between" align="flex-start" wrap="nowrap">
                    <Stack gap={2} style={{ minWidth: 0 }}>
                        <Title order={4}>Approval levels</Title>

                        <Text size="sm" c="dimmed">
                            Signatories within a level approve in parallel. All must approve before
                            the next level begins.
                        </Text>
                    </Stack>

                    <Badge variant="light" style={{ flexShrink: 0 }}>
                        {levels.length} {levels.length === 1 ? "level" : "levels"}
                    </Badge>
                </Group>

                {levels.map((level, index) => (
                    <Paper key={level.id} withBorder radius="sm" p={{ base: "sm", sm: "md" }}>
                        <Stack gap="md">
                            <Group justify="space-between" align="center" wrap="nowrap" gap="xs">
                                <Group gap="sm" wrap="nowrap" style={{ flex: 1, minWidth: 0 }}>
                                    <ThemeIcon
                                        variant="light"
                                        size="lg"
                                        radius="sm"
                                        style={{ flexShrink: 0 }}
                                    >
                                        {index + 1}
                                    </ThemeIcon>

                                    <TextInput
                                        aria-label={`Approval level ${index + 1} name`}
                                        value={level.name}
                                        onChange={(event) =>
                                            updateLevelName(level.id, event.currentTarget.value)
                                        }
                                        style={{ flex: 1, minWidth: 0 }}
                                    />
                                </Group>

                                <Tooltip label="Remove approval level">
                                    <ActionIcon
                                        variant="subtle"
                                        color="red"
                                        size="lg"
                                        onClick={() => removeLevel(level.id)}
                                        aria-label="Remove approval level"
                                    >
                                        <IconTrash size={16} />
                                    </ActionIcon>
                                </Tooltip>
                            </Group>

                            {level.signatories.length > 0 ? (
                                <Stack gap={0}>
                                    {level.signatories.map((userId) => {
                                        const user = getUser(userId);

                                        if (!user) return null;

                                        return (
                                            <Group
                                                key={userId}
                                                justify="space-between"
                                                wrap="nowrap"
                                                gap="xs"
                                                py="xs"
                                                style={{
                                                    borderBottom:
                                                        "1px solid var(--mantine-color-default-border)",
                                                }}
                                            >
                                                <Group
                                                    gap="sm"
                                                    wrap="nowrap"
                                                    style={{ minWidth: 0 }}
                                                >
                                                    <Avatar size="sm" radius="xl">
                                                        {getInitials(user.name)}
                                                    </Avatar>

                                                    <Box style={{ minWidth: 0 }}>
                                                        <Text size="sm" fw={500} truncate>
                                                            {user.name}
                                                        </Text>

                                                        <Text size="xs" c="dimmed" truncate>
                                                            {user.email}
                                                        </Text>
                                                    </Box>
                                                </Group>

                                                <ActionIcon
                                                    variant="subtle"
                                                    color="gray"
                                                    size="lg"
                                                    onClick={() =>
                                                        removeSignatory(level.id, userId)
                                                    }
                                                    aria-label="Remove signatory"
                                                >
                                                    <IconX size={15} />
                                                </ActionIcon>
                                            </Group>
                                        );
                                    })}
                                </Stack>
                            ) : (
                                <Text size="sm" c="dimmed">
                                    No signatories assigned yet.
                                </Text>
                            )}

                            <Select
                                placeholder="Add a signatory"
                                size="sm"
                                searchable
                                searchValue={search}
                                onSearchChange={setSearch}
                                leftSection={
                                    signatoriesQuery.isFetching ? (
                                        <Loader size={14} />
                                    ) : (
                                        <IconUsers size={16} />
                                    )
                                }
                                data={availableUsers}
                                value={null}
                                onChange={(value) => addSignatory(level.id, value)}
                                nothingFoundMessage={
                                    signatoriesQuery.isFetching
                                        ? "Loading signatories..."
                                        : "No available signatories"
                                }
                                disabled={signatoriesQuery.isError}
                                maxDropdownHeight={280}
                                comboboxProps={{ position: "bottom", middlewares: { flip: true } }}
                            />
                        </Stack>
                    </Paper>
                ))}

                {signatoriesQuery.isError && (
                    <Alert color="red" title="Unable to load signatories">
                        <Group justify="space-between" align="center" gap="xs">
                            <Text size="sm">{signatoriesQuery.error.message}</Text>

                            <Button
                                size="xs"
                                variant="light"
                                loading={signatoriesQuery.isFetching}
                                onClick={() => signatoriesQuery.refetch()}
                            >
                                Retry
                            </Button>
                        </Group>
                    </Alert>
                )}

                <Button
                    variant="light"
                    color="gray"
                    leftSection={<IconPlus size={16} />}
                    onClick={addLevel}
                    fullWidth
                >
                    Add approval level
                </Button>
            </Stack>

            <Paper withBorder radius="sm" p={{ base: "sm", sm: "md" }}>
                <Group justify="space-between" mb="sm">
                    <Text fw={600} size="sm">
                        Workflow summary
                    </Text>

                    <Badge variant="light">{assignedSignatories.length} signatories</Badge>
                </Group>

                <SimpleGrid cols={{ base: 2, sm: 3 }}>
                    <Box style={{ gridColumn: "1 / -1" }} hiddenFrom="sm">
                        <Text size="xs" c="dimmed">
                            Document
                        </Text>

                        <Text size="sm" fw={500} truncate>
                            {document.original_filename}
                        </Text>
                        <DocumentId id={String(document.id)} />
                    </Box>

                    <Box visibleFrom="sm" style={{ minWidth: 0 }}>
                        <Text size="xs" c="dimmed">
                            Document
                        </Text>

                        <Text size="sm" fw={500} lineClamp={1}>
                            {document.original_filename}
                        </Text>
                        <DocumentId id={String(document.id)} />
                    </Box>

                    <Box>
                        <Text size="xs" c="dimmed">
                            Approval levels
                        </Text>

                        <Text size="sm" fw={500}>
                            {levels.length}
                        </Text>
                    </Box>

                    <Box>
                        <Text size="xs" c="dimmed">
                            Signatories
                        </Text>

                        <Text size="sm" fw={500}>
                            {assignedSignatories.length}
                        </Text>
                    </Box>
                </SimpleGrid>
            </Paper>

            {submitError && (
                <Alert color="red" title="Workflow not saved">
                    {submitError}
                </Alert>
            )}

            <Box
                py="sm"
                style={{
                    position: "sticky",
                    bottom: 0,
                    zIndex: 1,
                    background: "var(--mantine-color-body)",
                    borderTop: "1px solid var(--mantine-color-default-border)",
                }}
            >
                <Group justify="flex-end">
                    <Button
                        rightSection={<IconArrowRight size={16} />}
                        disabled={!canContinue}
                        loading={submitting}
                        onClick={continueToPlacement}
                        w={{ base: "100%", sm: "auto" }}
                    >
                        <Box component="span" visibleFrom="sm">
                            {initial
                                ? "Save and continue to signature placement"
                                : "Continue to signature placement"}
                        </Box>
                        <Box component="span" hiddenFrom="sm">
                            {initial ? "Save and place signatures" : "Place signatures"}
                        </Box>
                    </Button>
                </Group>
            </Box>
        </Stack>
    );
}
