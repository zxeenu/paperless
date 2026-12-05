import {
    ActionIcon,
    Avatar,
    Badge,
    Box,
    Button,
    Divider,
    Group,
    Paper,
    Progress,
    ScrollArea,
    Stack,
    Text,
    ThemeIcon,
    Tooltip,
    UnstyledButton,
} from "@mantine/core";
import {
    IconCheck,
    IconChevronRight,
    IconCircle,
    IconCircleCheck,
    IconTrash,
    IconUser,
} from "@tabler/icons-react";
import type {
    WorkflowLevel,
    WorkflowSignatory,
} from "@/components/ElectronicSignatureWorkflowBuilder";
import type { SignatureField } from "@/components/PdfSignaturePlacement";

interface SignatureWorkflowSidebarProps {
    levels: WorkflowLevel[];
    signatories: WorkflowSignatory[];
    fields: SignatureField[];
    selectedSignatory: string | null;
    onSelectSignatory: (id: string) => void;
    onRemoveSignatoryFields: (id: string) => void;
}

function initials(name: string) {
    return name
        .split(/\s+/)
        .map((part) => part[0])
        .slice(0, 2)
        .join("")
        .toUpperCase();
}

export default function SignatureWorkflowSidebar({
    levels,
    signatories,
    fields,
    selectedSignatory,
    onSelectSignatory,
    onRemoveSignatoryFields,
}: SignatureWorkflowSidebarProps) {
    const signatoryHasField = (signatoryId: string) =>
        fields.some((field) => field.signatoryId === signatoryId);

    const assignedCount = signatories.filter((person) => signatoryHasField(person.id)).length;

    const completeLevelCount = levels.filter(
        (level) => level.signatories.length > 0 && level.signatories.every(signatoryHasField),
    ).length;

    const signatoryProgress = signatories.length ? (assignedCount / signatories.length) * 100 : 0;
    const levelProgress = levels.length ? (completeLevelCount / levels.length) * 100 : 0;

    const nextUnassignedId = levels
        .flatMap((level) => level.signatories)
        .find((id) => !signatoryHasField(id));

    const selectedPerson = signatories.find((person) => person.id === selectedSignatory);

    return (
        <Paper
            withBorder
            radius="sm"
            p="sm"
            style={{
                width: 300,
                minWidth: 280,
                alignSelf: "flex-start",
                position: "sticky",
                top: 16,
            }}
        >
            <Stack gap="md">
                <Box>
                    <Text fw={700} size="sm">
                        Workflow placement
                    </Text>
                    <Text size="xs" c="dimmed">
                        Assign at least one signature box to every person.
                    </Text>
                </Box>

                <Stack gap="sm">
                    <Box>
                        <Group justify="space-between" mb={5}>
                            <Text size="xs" fw={600}>
                                Signatories
                            </Text>
                            <Text size="xs" c="dimmed">
                                {assignedCount}/{signatories.length}
                            </Text>
                        </Group>
                        <Progress value={signatoryProgress} size="sm" radius="xl" />
                        <Text size="xs" c="dimmed" mt={4}>
                            {Math.round(signatoryProgress)}% assigned
                        </Text>
                    </Box>

                    <Box>
                        <Group justify="space-between" mb={5}>
                            <Text size="xs" fw={600}>
                                Approval levels
                            </Text>
                            <Text size="xs" c="dimmed">
                                {completeLevelCount}/{levels.length}
                            </Text>
                        </Group>
                        <Progress value={levelProgress} size="sm" radius="xl" color="teal" />
                        <Text size="xs" c="dimmed" mt={4}>
                            {Math.round(levelProgress)}% complete
                        </Text>
                    </Box>
                </Stack>

                {nextUnassignedId && (
                    <Button
                        size="sm"
                        fullWidth
                        rightSection={<IconChevronRight size={15} />}
                        onClick={() => onSelectSignatory(nextUnassignedId)}
                    >
                        Next person to assign
                    </Button>
                )}

                <Divider />

                <ScrollArea.Autosize mah="calc(100vh - 390px)" type="auto">
                    <Stack gap="md">
                        {levels.map((level, levelIndex) => {
                            const people = level.signatories
                                .map((id) => signatories.find((person) => person.id === id))
                                .filter((person): person is WorkflowSignatory => Boolean(person));
                            const levelComplete =
                                people.length > 0 &&
                                people.every((person) => signatoryHasField(person.id));
                            const levelAssigned = people.filter((person) =>
                                signatoryHasField(person.id),
                            ).length;

                            return (
                                <Stack key={level.id} gap={6}>
                                    <Group justify="space-between" align="center">
                                        <Box style={{ minWidth: 0, flex: 1 }}>
                                            <Text size="xs" c="dimmed" fw={700} tt="uppercase">
                                                Level {levelIndex + 1}
                                            </Text>
                                            <Text size="sm" fw={600} lineClamp={1}>
                                                {level.name}
                                            </Text>
                                        </Box>
                                        <Badge
                                            size="xs"
                                            variant="light"
                                            color={levelComplete ? "teal" : "gray"}
                                            leftSection={
                                                levelComplete ? <IconCheck size={10} /> : undefined
                                            }
                                        >
                                            {levelAssigned}/{people.length}
                                        </Badge>
                                    </Group>

                                    <Stack gap={4}>
                                        {people.map((person) => {
                                            const isAssigned = signatoryHasField(person.id);
                                            const isSelected = person.id === selectedSignatory;
                                            const personFields = fields.filter(
                                                (field) => field.signatoryId === person.id,
                                            );
                                            const pages = [
                                                ...new Set(personFields.map((field) => field.page)),
                                            ].sort((a, b) => a - b);

                                            return (
                                                <Group
                                                    key={person.id}
                                                    gap={4}
                                                    wrap="nowrap"
                                                    align="stretch"
                                                >
                                                    <UnstyledButton
                                                        onClick={() => onSelectSignatory(person.id)}
                                                        aria-pressed={isSelected}
                                                        style={{
                                                            display: "block",
                                                            flex: 1,
                                                            minWidth: 0,
                                                            padding: "8px",
                                                            borderRadius:
                                                                "var(--mantine-radius-sm)",
                                                            border: `1px solid ${
                                                                isSelected
                                                                    ? "var(--mantine-primary-color-filled)"
                                                                    : "var(--mantine-color-default-border)"
                                                            }`,
                                                            background: isSelected
                                                                ? "var(--mantine-primary-color-light)"
                                                                : "transparent",
                                                        }}
                                                    >
                                                        <Group gap="sm" wrap="nowrap">
                                                            <Avatar
                                                                size="sm"
                                                                radius="xl"
                                                                color={isAssigned ? "teal" : "gray"}
                                                            >
                                                                {initials(person.name)}
                                                            </Avatar>
                                                            <Box style={{ minWidth: 0, flex: 1 }}>
                                                                <Text
                                                                    size="sm"
                                                                    fw={600}
                                                                    lineClamp={1}
                                                                >
                                                                    {person.name}
                                                                </Text>
                                                                <Text
                                                                    size="xs"
                                                                    c="dimmed"
                                                                    lineClamp={1}
                                                                >
                                                                    {isAssigned
                                                                        ? `${personFields.length} ${
                                                                              personFields.length ===
                                                                              1
                                                                                  ? "box"
                                                                                  : "boxes"
                                                                          } · Page${pages.length === 1 ? "" : "s"} ${pages.join(", ")}`
                                                                        : "Needs a signature box"}
                                                                </Text>
                                                            </Box>
                                                            <ThemeIcon
                                                                size="sm"
                                                                radius="xl"
                                                                variant="light"
                                                                color={isAssigned ? "teal" : "gray"}
                                                            >
                                                                {isAssigned ? (
                                                                    <IconCircleCheck size={14} />
                                                                ) : (
                                                                    <IconCircle size={14} />
                                                                )}
                                                            </ThemeIcon>
                                                        </Group>
                                                    </UnstyledButton>
                                                    <Tooltip
                                                        label={`Remove all ${personFields.length} signature box${personFields.length === 1 ? "" : "es"}`}
                                                    >
                                                        <ActionIcon
                                                            color="red"
                                                            variant="subtle"
                                                            size="lg"
                                                            aria-label={`Remove all signature boxes for ${person.name}`}
                                                            disabled={personFields.length === 0}
                                                            onClick={() =>
                                                                onRemoveSignatoryFields(person.id)
                                                            }
                                                        >
                                                            <IconTrash size={15} />
                                                        </ActionIcon>
                                                    </Tooltip>
                                                </Group>
                                            );
                                        })}
                                        {people.length === 0 && (
                                            <Text size="xs" c="dimmed">
                                                No signatories assigned to this level.
                                            </Text>
                                        )}
                                    </Stack>
                                </Stack>
                            );
                        })}
                    </Stack>
                </ScrollArea.Autosize>

                <Divider />

                <Group gap="xs" wrap="nowrap">
                    <ThemeIcon variant="light" size="lg" radius="xl">
                        <IconUser size={16} />
                    </ThemeIcon>
                    <Box style={{ minWidth: 0 }}>
                        <Text size="xs" c="dimmed">
                            Currently placing for
                        </Text>
                        <Text size="sm" fw={600} lineClamp={1}>
                            {selectedPerson?.name ?? "No one selected"}
                        </Text>
                    </Box>
                </Group>
            </Stack>
        </Paper>
    );
}
