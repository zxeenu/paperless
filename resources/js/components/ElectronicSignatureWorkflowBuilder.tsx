import {
    ActionIcon,
    Avatar,
    Badge,
    Box,
    Button,
    Divider,
    Group,
    Paper,
    Select,
    SimpleGrid,
    Stack,
    Stepper,
    Text,
    TextInput,
    ThemeIcon,
    Title,
    Tooltip,
} from "@mantine/core";
import {
    IconArrowLeft,
    IconArrowRight,
    IconCheck,
    IconFileText,
    IconPlus,
    IconTrash,
    IconUsers,
    IconX,
} from "@tabler/icons-react";
import { useMemo, useState } from "react";

type WorkflowDocument = {
    id: string | number;
    original_filename: string;
};

interface ElectronicSignatureWorkflowBuilderProps {
    document: WorkflowDocument;
}

interface Signatory {
    id: string;
    name: string;
    email: string;
}

interface WorkflowLevel {
    id: string;
    name: string;
    signatories: string[];
}

interface SignatureField {
    id: string;
    signatoryId: string;
    page: number;
    x: number;
    y: number;
}

const users: Signatory[] = [
    { id: "user-1", name: "Alice Johnson", email: "alice@example.com" },
    { id: "user-2", name: "Bob Williams", email: "bob@example.com" },
    { id: "user-3", name: "Charlie Brown", email: "charlie@example.com" },
    { id: "user-4", name: "David Miller", email: "david@example.com" },
    { id: "user-5", name: "Eve Davis", email: "eve@example.com" },
    { id: "user-6", name: "Frank Wilson", email: "frank@example.com" },
];

const initialLevels: WorkflowLevel[] = [
    {
        id: "level-1",
        name: "Initial Review",
        signatories: ["user-1", "user-2"],
    },
    {
        id: "level-2",
        name: "Department Approval",
        signatories: ["user-3", "user-4"],
    },
    {
        id: "level-3",
        name: "Final Approval",
        signatories: ["user-5"],
    },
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
}: ElectronicSignatureWorkflowBuilderProps) {
    const [activeStep, setActiveStep] = useState(0);
    const [workflowName, setWorkflowName] = useState(
        `${document.original_filename.replace(/\.pdf$/i, "")} - Approval`,
    );
    const [levels, setLevels] = useState<WorkflowLevel[]>(initialLevels);
    const [signatureFields, setSignatureFields] = useState<SignatureField[]>([]);
    const [selectedSignatory, setSelectedSignatory] = useState<string | null>("user-1");
    const [draftSaved, setDraftSaved] = useState(false);

    const assignedSignatories = useMemo(
        () => levels.flatMap((level) => level.signatories),
        [levels],
    );

    const assignedUsers = users.filter((user) => assignedSignatories.includes(user.id));
    const allSignatoriesAssigned = levels.every((level) => level.signatories.length > 0);
    const canContinue = levels.length > 0 && allSignatoriesAssigned;

    function addLevel() {
        setLevels((current) => [
            ...current,
            {
                id: `level-${Date.now()}`,
                name: `Level ${current.length + 1}`,
                signatories: [],
            },
        ]);
        setDraftSaved(false);
    }

    function removeLevel(levelId: string) {
        setLevels((current) => current.filter((level) => level.id !== levelId));
        setDraftSaved(false);
    }

    function updateLevelName(levelId: string, name: string) {
        setLevels((current) =>
            current.map((level) => (level.id === levelId ? { ...level, name } : level)),
        );
        setDraftSaved(false);
    }

    function addSignatory(levelId: string, userId: string | null) {
        if (!userId) return;

        if (assignedSignatories.includes(userId)) return;

        setLevels((current) =>
            current.map((level) =>
                level.id === levelId
                    ? {
                          ...level,
                          signatories: [...level.signatories, userId],
                      }
                    : level,
            ),
        );

        setDraftSaved(false);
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

        setDraftSaved(false);
    }

    function addSignatureField() {
        if (!selectedSignatory) return;

        setSignatureFields((current) => [
            ...current,
            {
                id: `field-${Date.now()}`,
                signatoryId: selectedSignatory,
                page: 1,
                x: 8 + (current.length % 3) * 29,
                y: 65 + Math.floor(current.length / 3) * 12,
            },
        ]);

        setDraftSaved(false);
    }

    function removeSignatureField(fieldId: string) {
        setSignatureFields((current) => current.filter((field) => field.id !== fieldId));
        setDraftSaved(false);
    }

    function saveDraft() {
        // Prototype only: backend persistence will be implemented later.
        setDraftSaved(true);
    }

    function startSigning() {
        // Prototype only: actual workflow activation will be implemented later.
        setDraftSaved(true);
    }

    function availableUsers(levelId: string) {
        const otherAssignments = levels
            .filter((level) => level.id !== levelId)
            .flatMap((level) => level.signatories);

        return users
            .filter((user) => !otherAssignments.includes(user.id))
            .map((user) => ({
                value: user.id,
                label: user.name,
            }));
    }

    function getUser(userId: string) {
        return users.find((user) => user.id === userId);
    }

    function getUserLevel(userId: string) {
        return levels.find((level) => level.signatories.includes(userId));
    }

    return (
        <Stack gap="lg">
            {/* Stepper */}
            <Paper withBorder radius="sm" p="md">
                <Stepper active={activeStep} size="sm" allowNextStepsSelect={false}>
                    <Stepper.Step
                        label="Configure workflow"
                        description="Document and signatories"
                    />

                    <Stepper.Step
                        label="Signature placement"
                        description="Assign signature fields"
                    />
                </Stepper>
            </Paper>

            {activeStep === 0 && (
                <Stack gap="lg">
                    {/* Workflow details */}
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
                                            <Text size="xs" c="dimmed">
                                                Selected from your documents
                                            </Text>
                                        </Box>
                                    </Group>
                                </Paper>
                            </Box>
                        </Stack>
                    </Paper>

                    {/* Signing levels */}
                    <Stack gap="sm">
                        <Group justify="space-between" align="center">
                            <Stack gap={2}>
                                <Title order={4}>Approval levels</Title>
                                <Text size="sm" c="dimmed">
                                    Signatories within a level approve in parallel. All must approve
                                    before the next level begins.
                                </Text>
                            </Stack>

                            <Badge variant="light">{levels.length} levels</Badge>
                        </Group>

                        {levels.map((level, index) => (
                            <Paper key={level.id} withBorder radius="sm" p="md">
                                <Stack gap="md">
                                    <Group justify="space-between" align="center">
                                        <Group gap="sm">
                                            <ThemeIcon variant="light" size="lg" radius="sm">
                                                {index + 1}
                                            </ThemeIcon>

                                            <Box>
                                                <Text size="sm" fw={600}>
                                                    Level {index + 1}
                                                </Text>
                                                <Text size="xs" c="dimmed">
                                                    Approval stage
                                                </Text>
                                            </Box>
                                        </Group>

                                        <Tooltip label="Remove level">
                                            <ActionIcon
                                                variant="subtle"
                                                color="red"
                                                onClick={() => removeLevel(level.id)}
                                                disabled={levels.length === 1}
                                                aria-label="Remove level"
                                            >
                                                <IconTrash size={16} />
                                            </ActionIcon>
                                        </Tooltip>
                                    </Group>

                                    <TextInput
                                        label="Level name"
                                        size="sm"
                                        value={level.name}
                                        onChange={(event) =>
                                            updateLevelName(level.id, event.currentTarget.value)
                                        }
                                    />

                                    <Divider />

                                    <Group justify="space-between">
                                        <Text size="sm" fw={500}>
                                            Signatories
                                        </Text>

                                        <Badge
                                            variant="light"
                                            color={
                                                level.signatories.length > 0 ? "green" : "yellow"
                                            }
                                        >
                                            {level.signatories.length} assigned
                                        </Badge>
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
                                                        py="xs"
                                                        style={{
                                                            borderBottom:
                                                                "1px solid var(--mantine-color-default-border)",
                                                        }}
                                                    >
                                                        <Group gap="sm">
                                                            <Avatar size="sm" radius="xl">
                                                                {getInitials(user.name)}
                                                            </Avatar>

                                                            <Box>
                                                                <Text size="sm" fw={500}>
                                                                    {user.name}
                                                                </Text>
                                                                <Text size="xs" c="dimmed">
                                                                    {user.email}
                                                                </Text>
                                                            </Box>
                                                        </Group>

                                                        <ActionIcon
                                                            variant="subtle"
                                                            color="gray"
                                                            size="sm"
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
                                        leftSection={<IconUsers size={16} />}
                                        data={availableUsers(level.id).filter(
                                            (user) => !level.signatories.includes(user.value),
                                        )}
                                        value={null}
                                        onChange={(value) => addSignatory(level.id, value)}
                                        nothingFoundMessage="No available signatories"
                                    />
                                </Stack>
                            </Paper>
                        ))}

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

                    {/* Workflow summary */}
                    <Paper withBorder radius="sm" p="md">
                        <Group justify="space-between" mb="sm">
                            <Text fw={600} size="sm">
                                Workflow summary
                            </Text>

                            <Badge variant="light">{assignedSignatories.length} signatories</Badge>
                        </Group>

                        <SimpleGrid cols={{ base: 2, sm: 3 }}>
                            <Box>
                                <Text size="xs" c="dimmed">
                                    Document
                                </Text>
                                <Text size="sm" fw={500} lineClamp={1}>
                                    {document.original_filename}
                                </Text>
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

                    <Group justify="space-between">
                        <Button variant="default" onClick={saveDraft}>
                            Save draft
                        </Button>

                        <Button
                            rightSection={<IconArrowRight size={16} />}
                            disabled={!canContinue}
                            onClick={() => {
                                setActiveStep(1);
                                setDraftSaved(false);
                            }}
                        >
                            Continue to signature placement
                        </Button>
                    </Group>
                </Stack>
            )}

            {activeStep === 1 && (
                <Stack gap="lg">
                    <Group justify="space-between" align="center">
                        <Stack gap={2}>
                            <Title order={4}>Signature placement</Title>
                            <Text size="sm" c="dimmed">
                                Assign signature fields to the people who need to sign this
                                document.
                            </Text>
                        </Stack>

                        <Badge variant="light">{signatureFields.length} fields</Badge>
                    </Group>

                    <SimpleGrid cols={{ base: 1, lg: 2 }} spacing="lg">
                        {/* PDF preview */}
                        <Stack gap="sm">
                            <Paper withBorder radius="sm" p="sm">
                                <Group justify="space-between">
                                    <Group gap="xs">
                                        <IconFileText size={18} />
                                        <Text size="sm" fw={500}>
                                            {document.original_filename}
                                        </Text>
                                    </Group>

                                    <Badge variant="light">Page 1 of 1</Badge>
                                </Group>
                            </Paper>

                            <Paper
                                withBorder
                                radius="sm"
                                p="md"
                                style={{
                                    background: "var(--mantine-color-gray-light)",
                                }}
                            >
                                <Box
                                    style={{
                                        position: "relative",
                                        width: "100%",
                                        aspectRatio: "0.707",
                                        maxWidth: 520,
                                        margin: "0 auto",
                                        background: "white",
                                        color: "#333",
                                        boxShadow: "0 1px 5px rgba(0,0,0,0.12)",
                                        padding: "12%",
                                    }}
                                >
                                    <Stack gap="xl">
                                        <Title order={3} ta="center" c="dark">
                                            PURCHASE AGREEMENT
                                        </Title>

                                        <Text size="xs" c="dark" ta="center">
                                            SAMPLE DOCUMENT PREVIEW
                                        </Text>

                                        <Divider color="gray.3" />

                                        {Array.from({ length: 7 }, (_, index) => (
                                            <Box key={String(index)}>
                                                <Box
                                                    h={5}
                                                    w={index % 2 === 0 ? "100%" : "85%"}
                                                    bg="gray.3"
                                                    mb={6}
                                                />
                                                <Box h={5} w="92%" bg="gray.2" />
                                            </Box>
                                        ))}

                                        <Text size="xs" c="dark" fw={600}>
                                            SIGNATURES
                                        </Text>
                                    </Stack>

                                    {signatureFields.map((field) => {
                                        const user = getUser(field.signatoryId);

                                        return (
                                            <Box
                                                key={field.id}
                                                style={{
                                                    position: "absolute",
                                                    left: `${field.x}%`,
                                                    top: `${field.y}%`,
                                                    width: "27%",
                                                    height: "9%",
                                                    border: "2px dashed #228be6",
                                                    background: "rgba(34,139,230,0.08)",
                                                    display: "flex",
                                                    alignItems: "center",
                                                    justifyContent: "center",
                                                    padding: 4,
                                                }}
                                            >
                                                <Text
                                                    size="xs"
                                                    c="blue"
                                                    ta="center"
                                                    fw={600}
                                                    lineClamp={1}
                                                >
                                                    {user?.name ?? "Signatory"}
                                                </Text>
                                            </Box>
                                        );
                                    })}
                                </Box>
                            </Paper>

                            <Text size="xs" c="dimmed" ta="center">
                                Illustrative preview. Actual PDF rendering and draggable signature
                                fields will be implemented separately.
                            </Text>
                        </Stack>

                        {/* Signature field controls */}
                        <Stack gap="md">
                            <Paper withBorder radius="sm" p="md">
                                <Stack gap="md">
                                    <Title order={5}>Add signature field</Title>

                                    <Select
                                        label="Assign to signatory"
                                        placeholder="Select a signatory"
                                        searchable
                                        data={assignedUsers.map((user) => ({
                                            value: user.id,
                                            label: user.name,
                                        }))}
                                        value={selectedSignatory}
                                        onChange={setSelectedSignatory}
                                    />

                                    <Button
                                        leftSection={<IconPlus size={16} />}
                                        onClick={addSignatureField}
                                        disabled={!selectedSignatory}
                                        fullWidth
                                    >
                                        Add signature field
                                    </Button>
                                </Stack>
                            </Paper>

                            <Paper withBorder radius="sm" p="md">
                                <Group justify="space-between" mb="md">
                                    <Title order={5}>Assigned signature fields</Title>

                                    <Badge variant="light">{signatureFields.length}</Badge>
                                </Group>

                                {signatureFields.length === 0 ? (
                                    <Text size="sm" c="dimmed">
                                        No signature fields added. Select a signatory and add a
                                        field.
                                    </Text>
                                ) : (
                                    <Stack gap="xs">
                                        {signatureFields.map((field) => {
                                            const user = getUser(field.signatoryId);

                                            const level = getUserLevel(field.signatoryId);

                                            return (
                                                <Group
                                                    key={field.id}
                                                    justify="space-between"
                                                    wrap="nowrap"
                                                >
                                                    <Group gap="sm">
                                                        <ThemeIcon
                                                            variant="light"
                                                            size="lg"
                                                            radius="sm"
                                                        >
                                                            <IconFileText size={16} />
                                                        </ThemeIcon>

                                                        <Box>
                                                            <Text size="sm" fw={500}>
                                                                {user?.name}
                                                            </Text>

                                                            <Text size="xs" c="dimmed">
                                                                {level?.name} · Page {field.page}
                                                            </Text>
                                                        </Box>
                                                    </Group>

                                                    <ActionIcon
                                                        color="red"
                                                        variant="subtle"
                                                        onClick={() =>
                                                            removeSignatureField(field.id)
                                                        }
                                                        aria-label="Remove signature field"
                                                    >
                                                        <IconTrash size={16} />
                                                    </ActionIcon>
                                                </Group>
                                            );
                                        })}
                                    </Stack>
                                )}
                            </Paper>

                            <Paper withBorder radius="sm" p="md">
                                <Title order={5} mb="sm">
                                    Signing order
                                </Title>

                                <Stack gap="sm">
                                    {levels.map((level, index) => (
                                        <Group key={level.id} align="flex-start" gap="sm">
                                            <ThemeIcon variant="light" size="md" radius="xl">
                                                {index + 1}
                                            </ThemeIcon>

                                            <Box style={{ flex: 1 }}>
                                                <Text size="sm" fw={500}>
                                                    {level.name}
                                                </Text>

                                                <Text size="xs" c="dimmed">
                                                    {level.signatories
                                                        .map((id) => getUser(id)?.name)
                                                        .filter(Boolean)
                                                        .join(", ")}
                                                </Text>
                                            </Box>
                                        </Group>
                                    ))}
                                </Stack>
                            </Paper>
                        </Stack>
                    </SimpleGrid>

                    <Divider />

                    <Group justify="space-between">
                        <Button
                            variant="default"
                            leftSection={<IconArrowLeft size={16} />}
                            onClick={() => setActiveStep(0)}
                        >
                            Back to configuration
                        </Button>

                        <Group>
                            <Button variant="default" onClick={saveDraft}>
                                Save draft
                            </Button>

                            <Button
                                color="green"
                                leftSection={<IconCheck size={16} />}
                                onClick={startSigning}
                                disabled={signatureFields.length === 0}
                            >
                                Start signing
                            </Button>
                        </Group>
                    </Group>
                </Stack>
            )}
        </Stack>
    );
}
