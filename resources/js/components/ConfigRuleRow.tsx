import { router } from "@inertiajs/react";
import { Badge, Box, Button, Group, SegmentedControl, Stack, Text } from "@mantine/core";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import ConfigInput, { draftOf, TYPE_LABELS, valueOf } from "@/components/ConfigInput";
import type { ConfigRoutes } from "@/components/ConfigRow";
import { EnglishText } from "@/components/EnglishText";
import i18n from "@/i18n";
import type { components } from "@/types/api";

type ConfigRule = components["schemas"]["ConfigRuleItem"];
type RuleSetting = components["schemas"]["RuleSetting"];

/** What organizations may do with a setting the platform has a rule for. */
export type Access = "change" | "see" | "hidden";

export function accessOf(setting: Pick<RuleSetting, "overridable" | "hidden">): Access {
    if (setting.hidden) return "hidden";
    return setting.overridable ? "change" : "see";
}

export const ACCESS_LABELS: Record<Access, string> = {
    change: i18n.t("organization:configRuleRow.canChangeIt"),
    see: i18n.t("organization:configRuleRow.seesItLocked"),
    hidden: i18n.t("organization:configRuleRow.hidden"),
};

const ACCESS_HELP: Record<Access, string> = {
    change: i18n.t("organization:configRuleRow.thisIsTheirStarting"),
    see: i18n.t("organization:configRuleRow.organizationsSeeThisValue"),
    hidden: i18n.t("organization:configRuleRow.organizationsDonTSee"),
};

/** How a value reads in a sentence. */
export function describe(value: unknown): string {
    if (typeof value === "boolean") {
        return value
            ? i18n.t("organization:configRuleRow.valueOn")
            : i18n.t("organization:configRuleRow.valueOff");
    }
    if (value === "") return i18n.t("organization:configRuleRow.valueEmpty");
    if (Array.isArray(value)) {
        return value.length > 0 ? value.join(", ") : i18n.t("organization:configRuleRow.valueNone");
    }
    return typeof value === "string" ? `“${value}”` : JSON.stringify(value);
}

/**
 * The platform's rule for one organization setting: a value, and whether the organization may
 * change it. `scope` names who it applies to, such as "every organization". Saved through `routes`.
 */
export default function ConfigRuleRow({
    config,
    routes,
    scope,
    inheritedFrom,
}: {
    config: ConfigRule;
    routes: ConfigRoutes;
    scope: string;
    /** Where the value without this rule comes from, such as "the default". */
    inheritedFrom: string;
}) {
    const { t } = useTranslation("organization");

    const start = config.rule ?? config.inherited;
    const [draft, setDraft] = useState<unknown>(() => draftOf(config.type, start.value));
    const [access, setAccess] = useState<Access>(accessOf(start));
    const [error, setError] = useState<string | undefined>();
    const [saving, setSaving] = useState(false);

    function save() {
        const value = valueOf(config.type, draft);
        if (value === undefined) {
            setError(t("configRuleRow.thisIsnTValid"));
            return;
        }

        router.put(
            routes.save(config.key),
            {
                value: value as never,
                overridable: access === "change",
                hidden: access === "hidden",
            },
            {
                preserveScroll: true,
                onStart: () => setSaving(true),
                onFinish: () => setSaving(false),
                onSuccess: () => setError(undefined),
                onError: (errors) => setError(errors.value),
            },
        );
    }

    function remove() {
        router.delete(routes.reset(config.key), {
            preserveScroll: true,
            onSuccess: () => {
                setDraft(draftOf(config.type, config.inherited.value));
                setAccess(accessOf(config.inherited));
                setError(undefined);
            },
        });
    }

    return (
        <Stack gap="xs">
            <Box style={{ minWidth: 0 }}>
                <Group gap={6}>
                    <Text size="sm" fw={500}>
                        <EnglishText>{config.label}</EnglishText>
                    </Text>
                    <Badge size="xs" variant="light" color="gray" tt="none">
                        {TYPE_LABELS[config.type]}
                    </Badge>
                    {config.rule && (
                        <Badge
                            size="xs"
                            variant="light"
                            color={config.rule.hidden ? "grape" : undefined}
                            tt="none"
                        >
                            {
                                {
                                    change: t("configRuleRow.set"),
                                    see: t("configRuleRow.setAndLocked"),
                                    hidden: t("configRuleRow.setAndHidden"),
                                }[accessOf(config.rule)]
                            }
                        </Badge>
                    )}
                </Group>
                <Text size="xs" c="dimmed">
                    <EnglishText>{config.description}</EnglishText>
                </Text>
                <Text size="xs" c="dimmed" ff="monospace">
                    {config.key}
                </Text>
            </Box>

            {!config.rule && (
                <Text size="xs" c="dimmed">
                    {t(
                        {
                            change: "configRuleRow.notSetFor",
                            see: "configRuleRow.notSetForLocked",
                            hidden: "configRuleRow.notSetForHidden",
                        }[accessOf(config.inherited)] as "configRuleRow.notSetFor",
                        { scope, inheritedFrom, value: describe(config.inherited.value) },
                    )}
                </Text>
            )}

            <ConfigInput
                type={config.type}
                draft={draft}
                onChange={setDraft}
                error={error}
                choices={config.choices}
            />

            <Stack gap={4}>
                <Text size="sm" fw={500}>
                    {t("configRuleRow.organizations")}
                </Text>
                <SegmentedControl
                    size="xs"
                    value={access}
                    onChange={(value) => setAccess(value as Access)}
                    data={(Object.keys(ACCESS_LABELS) as Access[]).map((value) => ({
                        value,
                        label: ACCESS_LABELS[value],
                    }))}
                />
                <Text size="xs" c="dimmed">
                    {ACCESS_HELP[access]}
                </Text>
            </Stack>

            <Group justify="flex-end" gap="xs">
                {config.rule && (
                    <Button variant="subtle" color="gray" size="xs" onClick={remove}>
                        {t("configRuleRow.removeRule")}
                    </Button>
                )}
                <Button size="xs" loading={saving} onClick={save}>
                    {config.rule ? t("configRuleRow.save") : t("configRuleRow.setFor", { scope })}
                </Button>
            </Group>
        </Stack>
    );
}
