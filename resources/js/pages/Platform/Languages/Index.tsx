import { router, useForm } from "@inertiajs/react";
import {
    ActionIcon,
    Badge,
    Button,
    Group,
    Modal,
    Paper,
    ScrollArea,
    SegmentedControl,
    Stack,
    Switch,
    Table,
    Text,
    TextInput,
    Tooltip,
} from "@mantine/core";
import { IconPencil, IconPlus } from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import PageHeader from "@/components/PageHeader";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformLanguagesPageProps"];
type LanguageItem = components["schemas"]["LanguageItem"];
type Direction = components["schemas"]["LanguageDirection"];

/** Adds a language, or edits one when `language` is given. Its code can't change once added. */
function LanguageForm({ language, onDone }: { language: LanguageItem | null; onDone: () => void }) {
    const { t } = useTranslation("platform");

    const form = useForm({
        code: language?.code ?? "",
        name: language?.name ?? "",
        native_name: language?.native_name ?? "",
        direction: language?.direction ?? ("ltr" as Direction),
        enabled: language?.enabled ?? true,
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        const visit = { preserveScroll: true, onSuccess: onDone };

        if (language)
            form.patch(
                url.PATCH("/platform/languages/{language}", {
                    params: { path: { language: language.id } },
                }),
                visit,
            );
        else form.post(url.POST("/platform/languages"), visit);
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <TextInput
                    label={t("languages.code")}
                    description={t("languages.codeDescription")}
                    required
                    data-autofocus
                    disabled={language !== null}
                    value={form.data.code}
                    onChange={(event) => form.setData("code", event.currentTarget.value)}
                    error={form.errors.code}
                    maw={200}
                />
                <TextInput
                    label={t("languages.name")}
                    description={t("languages.nameDescription")}
                    required
                    value={form.data.name}
                    onChange={(event) => form.setData("name", event.currentTarget.value)}
                    error={form.errors.name}
                />
                <TextInput
                    label={t("languages.nativeName")}
                    description={t("languages.nativeNameDescription")}
                    required
                    dir={form.data.direction}
                    value={form.data.native_name}
                    onChange={(event) => form.setData("native_name", event.currentTarget.value)}
                    error={form.errors.native_name}
                />
                <Stack gap={4}>
                    <Text size="sm" fw={500}>
                        {t("languages.direction")}
                    </Text>
                    <SegmentedControl
                        value={form.data.direction}
                        onChange={(value) => form.setData("direction", value as Direction)}
                        data={[
                            { value: "ltr", label: t("languages.leftToRight") },
                            { value: "rtl", label: t("languages.rightToLeft") },
                        ]}
                    />
                </Stack>
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        {t("languages.cancel")}
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        {language ? t("languages.save") : t("languages.add")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

/** A switch that turns a language on or off as soon as it's flipped. */
function EnabledSwitch({ language }: { language: LanguageItem }) {
    const { t } = useTranslation("platform");
    const [saving, setSaving] = useState(false);

    return (
        <Switch
            checked={language.enabled}
            disabled={saving}
            aria-label={t("languages.turnOnOrOff", { language: language.name })}
            onChange={(event) =>
                router.patch(
                    url.PATCH("/platform/languages/{language}", {
                        params: { path: { language: language.id } },
                    }),
                    {
                        name: language.name,
                        native_name: language.native_name,
                        direction: language.direction,
                        enabled: event.currentTarget.checked,
                    },
                    {
                        preserveScroll: true,
                        onStart: () => setSaving(true),
                        onFinish: () => setSaving(false),
                    },
                )
            }
        />
    );
}

export default function PlatformLanguagesIndex({ languages }: PageProps) {
    const { t } = useTranslation("platform");
    const [editing, setEditing] = useState<LanguageItem | "new" | null>(null);

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("languages.title")}
                description={t("languages.description")}
                actions={
                    <Button leftSection={<IconPlus size={16} />} onClick={() => setEditing("new")}>
                        {t("languages.addLanguage")}
                    </Button>
                }
            />

            <Paper withBorder radius="sm">
                <ScrollArea>
                    <Table verticalSpacing="sm" miw={640}>
                        <Table.Thead>
                            <Table.Tr>
                                <Table.Th>{t("languages.language")}</Table.Th>
                                <Table.Th>{t("languages.code")}</Table.Th>
                                <Table.Th>{t("languages.direction")}</Table.Th>
                                <Table.Th>{t("languages.turnedOn")}</Table.Th>
                                <Table.Th w={60} />
                            </Table.Tr>
                        </Table.Thead>
                        <Table.Tbody>
                            <Table.Tr>
                                <Table.Td>
                                    <Text size="sm" fw={500}>
                                        {t("languages.english")}
                                    </Text>
                                    <Text size="xs" c="dimmed">
                                        {t("languages.englishNote")}
                                    </Text>
                                </Table.Td>
                                <Table.Td>
                                    <Badge variant="light" color="gray" tt="none">
                                        {/* i18n-ignore: a language code */}
                                        en
                                    </Badge>
                                </Table.Td>
                                <Table.Td>{t("languages.leftToRight")}</Table.Td>
                                <Table.Td>
                                    <Switch checked disabled aria-label={t("languages.english")} />
                                </Table.Td>
                                <Table.Td />
                            </Table.Tr>
                            {languages.map((language) => (
                                <Table.Tr key={language.id}>
                                    <Table.Td>
                                        <Text size="sm" fw={500}>
                                            {language.name}
                                        </Text>
                                        <Text size="sm" c="dimmed" dir={language.direction}>
                                            {language.native_name}
                                        </Text>
                                    </Table.Td>
                                    <Table.Td>
                                        <Badge variant="light" color="gray" tt="none">
                                            {language.code}
                                        </Badge>
                                    </Table.Td>
                                    <Table.Td>
                                        {language.direction === "rtl"
                                            ? t("languages.rightToLeft")
                                            : t("languages.leftToRight")}
                                    </Table.Td>
                                    <Table.Td>
                                        <EnabledSwitch language={language} />
                                    </Table.Td>
                                    <Table.Td>
                                        <Tooltip label={t("languages.edit")} withArrow>
                                            <ActionIcon
                                                variant="subtle"
                                                color="gray"
                                                aria-label={t("languages.edit")}
                                                onClick={() => setEditing(language)}
                                            >
                                                <IconPencil size={16} />
                                            </ActionIcon>
                                        </Tooltip>
                                    </Table.Td>
                                </Table.Tr>
                            ))}
                        </Table.Tbody>
                    </Table>
                </ScrollArea>
            </Paper>

            <Modal
                opened={editing !== null}
                onClose={() => setEditing(null)}
                title={
                    editing === "new" || editing === null
                        ? t("languages.addLanguage")
                        : t("languages.editLanguage", { language: editing.name })
                }
            >
                {editing !== null && (
                    <LanguageForm
                        language={editing === "new" ? null : editing}
                        onDone={() => setEditing(null)}
                    />
                )}
            </Modal>
        </Stack>
    );
}
