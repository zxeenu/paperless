import { router } from "@inertiajs/react";
import { Alert, Button, Group, MultiSelect, Radio, Stack, Text } from "@mantine/core";
import { IconAlertTriangle } from "@tabler/icons-react";
import { useState } from "react";
import type { components } from "@/types/api";

type RecallApproval = components["schemas"]["RecallApproval"];
type Scope = components["schemas"]["RecallApprovalScope"];

const SCOPES: { value: Scope; label: string; description: string }[] = [
    {
        value: "off",
        label: "No approval",
        description: "Creators recall their workflows straight away.",
    },
    {
        value: "everyone",
        label: "Everyone needs approval",
        description: "Every recall waits for someone allowed to decide recall requests.",
    },
    {
        value: "selected",
        label: "Selected members need approval",
        description:
            "Only the members chosen below wait for approval; everyone else recalls straight away.",
    },
];

/** Whose recalls in the organization need approval first. */
export default function RecallApprovalForm({ policy }: { policy: RecallApproval }) {
    const [scope, setScope] = useState<Scope>(policy.scope);
    const [userIds, setUserIds] = useState<string[]>(policy.user_ids);
    const [saving, setSaving] = useState(false);

    const changed =
        scope !== policy.scope ||
        userIds.length !== policy.user_ids.length ||
        userIds.some((id) => !policy.user_ids.includes(id));

    function save() {
        router.put(
            "/organization/recall-policy",
            { scope, user_ids: userIds },
            {
                preserveScroll: true,
                onStart: () => setSaving(true),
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
                    label="Members whose recalls need approval"
                    placeholder={userIds.length === 0 ? "Choose members" : undefined}
                    data={policy.members.map((member) => ({
                        value: member.id,
                        label: `${member.name} (${member.email})`,
                    }))}
                    value={userIds}
                    onChange={setUserIds}
                    searchable
                    clearable
                />
            )}

            {scope !== "off" && policy.decider_count === 0 && (
                <Alert color="orange" variant="light" icon={<IconAlertTriangle size={18} />}>
                    <Text size="sm">
                        Nobody here may decide recall requests yet, so recalls that need approval
                        can't be asked for. Give someone the “Decide recall requests” permission
                        through a role or a direct grant.
                    </Text>
                </Alert>
            )}

            <Group justify="flex-end">
                <Button
                    size="xs"
                    loading={saving}
                    disabled={!changed || (scope === "selected" && userIds.length === 0)}
                    onClick={save}
                >
                    Save
                </Button>
            </Group>
        </Stack>
    );
}
