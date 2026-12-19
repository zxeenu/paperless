import {
    ActionIcon,
    Alert,
    Avatar,
    Badge,
    Box,
    Button,
    Group,
    Loader,
    NumberInput,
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
import { useTranslation } from "react-i18next";
import DocumentId from "@/components/DocumentId";
import i18n from "@/i18n";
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
    /** Days its signatories have to decide once it's active; `null` for no limit. */
    slaDays?: number | null;
}

/** What a new level offers: 3 days, or the organization's limit if it's less. */
export function defaultSlaDays(maxSlaDays: number | null | undefined) {
    return Math.min(3, maxSlaDays ?? 3);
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
    /** The most days a level may give its signatories, or `null` for no limit. */
    maxSlaDays?: number | null;
    onContinue: (draft: SignatureWorkflowDraft) => Promise<void>;
}

function initialLevels(maxSlaDays: number | null | undefined): WorkflowLevel[] {
    return [
        {
            id: "level-1",
            name: i18n.t("workflows:electronicSignatureWorkflowBuilder.initialApproval"),
            signatories: [],
            slaDays: defaultSlaDays(maxSlaDays),
        },
    ];
}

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
    maxSlaDays,
    onContinue,
}: ElectronicSignatureWorkflowBuilderProps) {
    const { t } = useTranslation("workflows");

    const [workflowName, setWorkflowName] = useState(
        initial?.workflowName ?? `${document.original_filename.replace(/\.pdf$/i, "")} - Approval`,
    );

    const [levels, setLevels] = useState<WorkflowLevel[]>(
        initial?.levels ?? initialLevels(maxSlaDays),
    );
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
                throw new Error(t("electronicSignatureWorkflowBuilder.couldNotLoadEligible"));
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

    const slaLimit = maxSlaDays ?? 365;
    const slaError = (level: WorkflowLevel) =>
        level.slaDays != null && (level.slaDays < 1 || level.slaDays > slaLimit)
            ? t("electronicSignatureWorkflowBuilder.slaOutOfRange", { max: slaLimit })
            : null;

    const canContinue =
        levels.length > 0 &&
        levels.every((level) => level.signatories.length > 0 && !slaError(level)) &&
        Boolean(workflowName.trim());

    function addLevel() {
        setLevels((current) => [
            ...current,
            {
                id: `level-${crypto.randomUUID()}`,
                name: t("electronicSignatureWorkflowBuilder.level2", {
                    number: current.length + 1,
                }),
                signatories: [],
                slaDays: defaultSlaDays(maxSlaDays),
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

    function updateLevelSla(levelId: string, slaDays: number | null) {
        setLevels((current) =>
            current.map((level) => (level.id === levelId ? { ...level, slaDays } : level)),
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
                caught instanceof Error
                    ? caught.message
                    : t("electronicSignatureWorkflowBuilder.couldNotSaveThe"),
            );
        } finally {
            setSubmitting(false);
        }
    }

    return (
        <Stack gap="lg">
            <Paper withBorder radius="sm" p="md">
                <Stack gap="md">
                    <Title order={4}>
                        {t("electronicSignatureWorkflowBuilder.workflowDetails")}
                    </Title>

                    <TextInput
                        label={t("electronicSignatureWorkflowBuilder.workflowName")}
                        placeholder={t("electronicSignatureWorkflowBuilder.eGPurchaseAgreement")}
                        value={workflowName}
                        onChange={(event) => setWorkflowName(event.currentTarget.value)}
                    />

                    <Box>
                        <Text size="sm" fw={500} mb={6}>
                            {t("electronicSignatureWorkflowBuilder.document")}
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
                                        {t(
                                            "electronicSignatureWorkflowBuilder.selectedFromYourDocuments",
                                        )}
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
                        <Title order={4}>
                            {t("electronicSignatureWorkflowBuilder.approvalLevels")}
                        </Title>

                        <Text size="sm" c="dimmed">
                            {t("electronicSignatureWorkflowBuilder.signatoriesWithinALevel")}
                        </Text>
                    </Stack>

                    <Badge variant="light" style={{ flexShrink: 0 }}>
                        {t("electronicSignatureWorkflowBuilder.levelCount", {
                            count: levels.length,
                        })}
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
                                        aria-label={t(
                                            "electronicSignatureWorkflowBuilder.approvalLevelName",
                                            { number: index + 1 },
                                        )}
                                        value={level.name}
                                        onChange={(event) =>
                                            updateLevelName(level.id, event.currentTarget.value)
                                        }
                                        style={{ flex: 1, minWidth: 0 }}
                                    />
                                </Group>

                                <Tooltip
                                    label={t(
                                        "electronicSignatureWorkflowBuilder.removeApprovalLevel",
                                    )}
                                >
                                    <ActionIcon
                                        variant="subtle"
                                        color="red"
                                        size="lg"
                                        onClick={() => removeLevel(level.id)}
                                        aria-label={t(
                                            "electronicSignatureWorkflowBuilder.removeApprovalLevel",
                                        )}
                                    >
                                        <IconTrash size={16} />
                                    </ActionIcon>
                                </Tooltip>
                            </Group>

                            <NumberInput
                                label={t("electronicSignatureWorkflowBuilder.daysToSign")}
                                description={t(
                                    "electronicSignatureWorkflowBuilder.daysToSignHint",
                                    {
                                        max: slaLimit,
                                    },
                                )}
                                placeholder={t("electronicSignatureWorkflowBuilder.noLimit")}
                                value={level.slaDays ?? ""}
                                onChange={(value) =>
                                    updateLevelSla(
                                        level.id,
                                        typeof value === "number" ? value : null,
                                    )
                                }
                                error={slaError(level)}
                                min={1}
                                max={slaLimit}
                                allowDecimal={false}
                                allowNegative={false}
                                clampBehavior="none"
                                maw={220}
                            />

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
                                                    aria-label={t(
                                                        "electronicSignatureWorkflowBuilder.removeSignatory",
                                                    )}
                                                >
                                                    <IconX size={15} />
                                                </ActionIcon>
                                            </Group>
                                        );
                                    })}
                                </Stack>
                            ) : (
                                <Text size="sm" c="dimmed">
                                    {t(
                                        "electronicSignatureWorkflowBuilder.noSignatoriesAssignedYet",
                                    )}
                                </Text>
                            )}

                            <Select
                                placeholder={t("electronicSignatureWorkflowBuilder.addASignatory")}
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
                                        ? t("electronicSignatureWorkflowBuilder.loadingSignatories")
                                        : t(
                                              "electronicSignatureWorkflowBuilder.noAvailableSignatories",
                                          )
                                }
                                disabled={signatoriesQuery.isError}
                                maxDropdownHeight={280}
                                comboboxProps={{ position: "bottom", middlewares: { flip: true } }}
                            />
                        </Stack>
                    </Paper>
                ))}

                {signatoriesQuery.isError && (
                    <Alert
                        color="red"
                        title={t("electronicSignatureWorkflowBuilder.unableToLoadSignatories")}
                    >
                        <Group justify="space-between" align="center" gap="xs">
                            <Text size="sm">{signatoriesQuery.error.message}</Text>

                            <Button
                                size="xs"
                                variant="light"
                                loading={signatoriesQuery.isFetching}
                                onClick={() => signatoriesQuery.refetch()}
                            >
                                {t("electronicSignatureWorkflowBuilder.retry")}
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
                    {t("electronicSignatureWorkflowBuilder.addApprovalLevel")}
                </Button>
            </Stack>

            <Paper withBorder radius="sm" p={{ base: "sm", sm: "md" }}>
                <Group justify="space-between" mb="sm">
                    <Text fw={600} size="sm">
                        {t("electronicSignatureWorkflowBuilder.workflowSummary")}
                    </Text>

                    <Badge variant="light">
                        {t("electronicSignatureWorkflowBuilder.signatoryCount", {
                            count: assignedSignatories.length,
                        })}
                    </Badge>
                </Group>

                <SimpleGrid cols={{ base: 2, sm: 3 }}>
                    <Box style={{ gridColumn: "1 / -1" }} hiddenFrom="sm">
                        <Text size="xs" c="dimmed">
                            {t("electronicSignatureWorkflowBuilder.document")}
                        </Text>

                        <Text size="sm" fw={500} truncate>
                            {document.original_filename}
                        </Text>
                        <DocumentId id={String(document.id)} />
                    </Box>

                    <Box visibleFrom="sm" style={{ minWidth: 0 }}>
                        <Text size="xs" c="dimmed">
                            {t("electronicSignatureWorkflowBuilder.document")}
                        </Text>

                        <Text size="sm" fw={500} lineClamp={1}>
                            {document.original_filename}
                        </Text>
                        <DocumentId id={String(document.id)} />
                    </Box>

                    <Box>
                        <Text size="xs" c="dimmed">
                            {t("electronicSignatureWorkflowBuilder.approvalLevels")}
                        </Text>

                        <Text size="sm" fw={500}>
                            {levels.length}
                        </Text>
                    </Box>

                    <Box>
                        <Text size="xs" c="dimmed">
                            {t("electronicSignatureWorkflowBuilder.signatories2")}
                        </Text>

                        <Text size="sm" fw={500}>
                            {assignedSignatories.length}
                        </Text>
                    </Box>
                </SimpleGrid>
            </Paper>

            {submitError && (
                <Alert color="red" title={t("electronicSignatureWorkflowBuilder.workflowNotSaved")}>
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
                                ? t("electronicSignatureWorkflowBuilder.saveAndContinueTo")
                                : t(
                                      "electronicSignatureWorkflowBuilder.continueToSignaturePlacement",
                                  )}
                        </Box>
                        <Box component="span" hiddenFrom="sm">
                            {initial
                                ? t("electronicSignatureWorkflowBuilder.saveAndPlaceSignatures")
                                : t("electronicSignatureWorkflowBuilder.placeSignatures")}
                        </Box>
                    </Button>
                </Group>
            </Box>
        </Stack>
    );
}
