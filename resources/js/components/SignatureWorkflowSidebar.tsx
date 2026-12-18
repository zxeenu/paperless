import {
    ActionIcon,
    Avatar,
    Badge,
    Box,
    Button,
    Collapse,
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
    IconChevronDown,
    IconChevronRight,
    IconCircle,
    IconCircleCheck,
    IconTrash,
    IconUser,
} from "@tabler/icons-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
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
    /**
     * "side" sits beside the document and follows the scroll; "stacked" sits above it on
     * narrow screens, with the signatory list folded away until it's needed.
     */
    layout?: "side" | "stacked";
    /** The side layout's width in pixels. */
    width?: number;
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
    layout = "side",
    width = 300,
}: SignatureWorkflowSidebarProps) {
    const { t } = useTranslation("workflows");

    const stacked = layout === "stacked";
    const [listOpened, setListOpened] = useState(false);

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

    function selectSignatory(id: string) {
        onSelectSignatory(id);
        if (stacked) setListOpened(false);
    }

    const placingFor = (
        <Group gap="xs" wrap="nowrap" style={{ minWidth: 0, flex: 1 }}>
            <ThemeIcon variant="light" size="lg" radius="xl">
                <IconUser size={16} />
            </ThemeIcon>
            <Box style={{ minWidth: 0 }}>
                <Text size="xs" c="dimmed">
                    {t("signatureWorkflowSidebar.currentlyPlacingFor")}
                </Text>
                <Text size="sm" fw={600} lineClamp={1}>
                    {selectedPerson?.name ?? t("signatureWorkflowSidebar.noOneSelected")}
                </Text>
            </Box>
        </Group>
    );

    const nextPersonButton = nextUnassignedId && (
        <Button
            size="sm"
            fullWidth
            rightSection={<IconChevronRight size={15} />}
            onClick={() => selectSignatory(nextUnassignedId)}
        >
            {t("signatureWorkflowSidebar.nextPersonToAssign")}
        </Button>
    );

    const levelList = (
        <ScrollArea.Autosize mah={stacked ? "50vh" : "calc(100vh - 390px)"} type="auto">
            <Stack gap="md">
                {levels.map((level, levelIndex) => {
                    const people = level.signatories
                        .map((id) => signatories.find((person) => person.id === id))
                        .filter((person): person is WorkflowSignatory => Boolean(person));
                    const levelComplete =
                        people.length > 0 && people.every((person) => signatoryHasField(person.id));
                    const levelAssigned = people.filter((person) =>
                        signatoryHasField(person.id),
                    ).length;

                    return (
                        <Stack key={level.id} gap={6}>
                            <Group justify="space-between" align="center">
                                <Box style={{ minWidth: 0, flex: 1 }}>
                                    <Text size="xs" c="dimmed" fw={700} tt="uppercase">
                                        {t("signatureWorkflowSidebar.level", {
                                            number: levelIndex + 1,
                                        })}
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
                                {people.map((person) => (
                                    <SignatoryRow
                                        key={person.id}
                                        person={person}
                                        fields={fields.filter(
                                            (field) => field.signatoryId === person.id,
                                        )}
                                        selected={person.id === selectedSignatory}
                                        onSelect={() => selectSignatory(person.id)}
                                        onRemoveFields={() => onRemoveSignatoryFields(person.id)}
                                    />
                                ))}
                                {people.length === 0 && (
                                    <Text size="xs" c="dimmed">
                                        {t("signatureWorkflowSidebar.noSignatoriesAssignedTo")}
                                    </Text>
                                )}
                            </Stack>
                        </Stack>
                    );
                })}
            </Stack>
        </ScrollArea.Autosize>
    );

    if (stacked) {
        return (
            <Paper withBorder radius="sm" p="sm">
                <Stack gap="sm">
                    <Group justify="space-between" wrap="nowrap" gap="xs">
                        {placingFor}
                        <Button
                            variant="default"
                            size="xs"
                            rightSection={
                                <IconChevronDown
                                    size={14}
                                    style={{
                                        transform: listOpened ? "rotate(180deg)" : undefined,
                                        transition: "transform 150ms ease",
                                    }}
                                />
                            }
                            onClick={() => setListOpened((opened) => !opened)}
                            aria-expanded={listOpened}
                        >
                            {listOpened
                                ? t("signatureWorkflowSidebar.done")
                                : t("signatureWorkflowSidebar.change")}
                        </Button>
                    </Group>

                    <Group gap="xs" wrap="nowrap">
                        <Progress
                            value={signatoryProgress}
                            size="sm"
                            radius="xl"
                            style={{ flex: 1 }}
                        />
                        <Text size="xs" c="dimmed" style={{ flexShrink: 0 }}>
                            {t("signatureWorkflowSidebar.assigned", {
                                assignedCount,
                                length: signatories.length,
                            })}
                        </Text>
                    </Group>

                    <Collapse expanded={listOpened}>
                        <Stack gap="sm" pt={4}>
                            <Divider />
                            {levelList}
                        </Stack>
                    </Collapse>

                    {!listOpened && nextPersonButton}
                </Stack>
            </Paper>
        );
    }

    return (
        <Paper
            withBorder
            radius="sm"
            p="sm"
            style={{
                width,
                flexShrink: 0,
                alignSelf: "flex-start",
                position: "sticky",
                top: 16,
            }}
        >
            <Stack gap="md">
                <Box>
                    <Text fw={700} size="sm">
                        {t("signatureWorkflowSidebar.workflowPlacement")}
                    </Text>
                    <Text size="xs" c="dimmed">
                        {t("signatureWorkflowSidebar.assignAtLeastOne")}
                    </Text>
                </Box>

                <Stack gap="sm">
                    <Box>
                        <Group justify="space-between" mb={5}>
                            <Text size="xs" fw={600}>
                                {t("signatureWorkflowSidebar.signatories")}
                            </Text>
                            <Text size="xs" c="dimmed">
                                {assignedCount}/{signatories.length}
                            </Text>
                        </Group>
                        <Progress value={signatoryProgress} size="sm" radius="xl" />
                        <Text size="xs" c="dimmed" mt={4}>
                            {t("signatureWorkflowSidebar.assigned2", {
                                signatoryProgress: Math.round(signatoryProgress),
                            })}
                        </Text>
                    </Box>

                    <Box>
                        <Group justify="space-between" mb={5}>
                            <Text size="xs" fw={600}>
                                {t("signatureWorkflowSidebar.approvalLevels")}
                            </Text>
                            <Text size="xs" c="dimmed">
                                {completeLevelCount}/{levels.length}
                            </Text>
                        </Group>
                        <Progress value={levelProgress} size="sm" radius="xl" color="teal" />
                        <Text size="xs" c="dimmed" mt={4}>
                            {t("signatureWorkflowSidebar.complete", {
                                levelProgress: Math.round(levelProgress),
                            })}
                        </Text>
                    </Box>
                </Stack>

                {nextPersonButton}

                <Divider />

                {levelList}

                <Divider />

                {placingFor}
            </Stack>
        </Paper>
    );
}

function SignatoryRow({
    person,
    fields,
    selected,
    onSelect,
    onRemoveFields,
}: {
    person: WorkflowSignatory;
    fields: SignatureField[];
    selected: boolean;
    onSelect: () => void;
    onRemoveFields: () => void;
}) {
    const { t } = useTranslation("workflows");

    const assigned = fields.length > 0;
    const pages = [...new Set(fields.map((field) => field.page))].sort((a, b) => a - b);

    return (
        <Group gap={4} wrap="nowrap" align="stretch">
            <UnstyledButton
                onClick={onSelect}
                aria-pressed={selected}
                style={{
                    display: "block",
                    flex: 1,
                    minWidth: 0,
                    padding: "8px",
                    borderRadius: "var(--mantine-radius-sm)",
                    border: `1px solid ${
                        selected
                            ? "var(--mantine-primary-color-filled)"
                            : "var(--mantine-color-default-border)"
                    }`,
                    background: selected ? "var(--mantine-primary-color-light)" : "transparent",
                }}
            >
                <Group gap="sm" wrap="nowrap">
                    <Avatar size="sm" radius="xl" color={assigned ? "teal" : "gray"}>
                        {initials(person.name)}
                    </Avatar>
                    <Box style={{ minWidth: 0, flex: 1 }}>
                        <Text size="sm" fw={600} lineClamp={1}>
                            {person.name}
                        </Text>
                        <Text size="xs" c="dimmed" lineClamp={1}>
                            {assigned
                                ? t(
                                      pages.length === 1
                                          ? "signatureWorkflowSidebar.boxesOnPage"
                                          : "signatureWorkflowSidebar.boxesOnPages",
                                      { count: fields.length, pages: pages.join(", ") },
                                  )
                                : t("signatureWorkflowSidebar.needsASignatureBox")}
                        </Text>
                    </Box>
                    <ThemeIcon
                        size="sm"
                        radius="xl"
                        variant="light"
                        color={assigned ? "teal" : "gray"}
                    >
                        {assigned ? <IconCircleCheck size={14} /> : <IconCircle size={14} />}
                    </ThemeIcon>
                </Group>
            </UnstyledButton>
            <Tooltip label={t("signatureWorkflowSidebar.removeAllBoxes", { count: fields.length })}>
                <ActionIcon
                    color="red"
                    variant="subtle"
                    size="lg"
                    aria-label={t("signatureWorkflowSidebar.removeAllSignatureBoxes", {
                        name: person.name,
                    })}
                    disabled={!assigned}
                    onClick={onRemoveFields}
                    style={{ alignSelf: "center" }}
                >
                    <IconTrash size={15} />
                </ActionIcon>
            </Tooltip>
        </Group>
    );
}
