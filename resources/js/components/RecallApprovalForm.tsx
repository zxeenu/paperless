import { router } from "@inertiajs/react";
import { Alert, Button, Group, MultiSelect, Radio, Stack, Text } from "@mantine/core";
import { IconAlertTriangle } from "@tabler/icons-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import i18n from "@/i18n";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type RecallApproval = components["schemas"]["RecallApproval"];
type Scope = components["schemas"]["RecallApprovalScope"];

const SCOPES: { value: Scope; label: string; description: string }[] = [
    {
        value: "off",
        label: i18n.t("workflows:recallApprovalForm.noApproval"),
        description: i18n.t("workflows:recallApprovalForm.creatorsRecallTheirWorkflows"),
    },
    {
        value: "everyone",
        label: i18n.t("workflows:recallApprovalForm.everyoneNeedsApproval"),
        description: i18n.t("workflows:recallApprovalForm.everyRecallWaitsFor"),
    },
    {
        value: "selected",
        label: i18n.t("workflows:recallApprovalForm.selectedMembersNeedApproval"),
        description: i18n.t("workflows:recallApprovalForm.onlyTheMembersChosen"),
    },
];

/** Whose recalls in the organization need approval first. */
export default function RecallApprovalForm({ policy }: { policy: RecallApproval }) {
    const { t } = useTranslation("workflows");

    const [scope, setScope] = useState<Scope>(policy.scope);
    const [userIds, setUserIds] = useState<string[]>(policy.user_ids);
    const [saving, setSaving] = useState(false);
    const [error, setError] = useState<string>();

    const changed =
        scope !== policy.scope ||
        userIds.length !== policy.user_ids.length ||
        userIds.some((id) => !policy.user_ids.includes(id));

    function save() {
        router.put(
            url.PUT("/organization/recall-policy"),
            { scope, user_ids: userIds },
            {
                preserveScroll: true,
                onStart: () => setSaving(true),
                onSuccess: () => setError(undefined),
                onError: (errors) => setError(errors.user_ids),
                onFinish: () => setSaving(false),
            },
        );
    }

    return (
        <Stack gap="md">
            <Radio.Group value={scope} onChange={(value) => setScope(value as Scope)}>
                <Stack gap="sm">
                    {SCOPES.map((option) => (
                        <Radio
                            key={option.value}
                            value={option.value}
                            label={option.label}
                            description={option.description}
                        />
                    ))}
                </Stack>
            </Radio.Group>

            {scope === "selected" && (
                <MultiSelect
                    label={t("recallApprovalForm.membersWhoseRecallsNeed")}
                    placeholder={
                        userIds.length === 0 ? t("recallApprovalForm.chooseMembers") : undefined
                    }
                    data={policy.members.map((member) => ({
                        value: member.id,
                        label: `${member.name} (${member.email})`,
                    }))}
                    value={userIds}
                    onChange={(value) => {
                        setUserIds(value);
                        setError(undefined);
                    }}
                    searchable
                    clearable
                    error={error}
                />
            )}

            {scope !== "off" && policy.decider_count === 0 && (
                <Alert color="orange" variant="light" icon={<IconAlertTriangle size={18} />}>
                    <Text size="sm">{t("recallApprovalForm.nobodyHereMayDecide")}</Text>
                </Alert>
            )}

            <Group justify="flex-end">
                <Button
                    size="xs"
                    loading={saving}
                    disabled={!changed || (scope === "selected" && userIds.length === 0)}
                    onClick={save}
                >
                    {t("recallApprovalForm.save")}
                </Button>
            </Group>
        </Stack>
    );
}
