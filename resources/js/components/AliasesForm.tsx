import { useForm } from "@inertiajs/react";
import { Button, Group, Stack, TextInput } from "@mantine/core";
import type { FormEvent } from "react";
import { useTranslation } from "react-i18next";
import type { components } from "@/types/api";

type AliasField = components["schemas"]["AliasField"];

/**
 * A name written in each of `fields`' languages, saved together to `path`. Each input runs in its
 * language's direction; an empty one removes that name.
 */
export default function AliasesForm({ fields, path }: { fields: AliasField[]; path: string }) {
    const { t } = useTranslation();

    const form = useForm({
        aliases: fields.map((field) => ({ code: field.code, name: field.name })),
    });
    const errors = form.errors as Record<string, string | undefined>;

    function submit(event: FormEvent) {
        event.preventDefault();
        form.put(path, { preserveScroll: true, preserveState: true });
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                {fields.map((field, index) => (
                    <TextInput
                        key={field.code}
                        label={t("aliasesForm.nameIn", {
                            language: field.language,
                            native: field.native_name,
                        })}
                        dir={field.direction}
                        maxLength={255}
                        value={form.data.aliases[index]?.name ?? ""}
                        onChange={(event) => {
                            const name = event.currentTarget.value;
                            form.setData(
                                "aliases",
                                form.data.aliases.map((alias, at) =>
                                    at === index ? { ...alias, name } : alias,
                                ),
                            );
                        }}
                        error={errors[`aliases.${field.code}`] ?? errors[`aliases.${index}.name`]}
                    />
                ))}
                <Group justify="flex-end">
                    <Button type="submit" loading={form.processing} disabled={!form.isDirty}>
                        {t("aliasesForm.save")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}
