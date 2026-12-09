import { Group, Select } from "@mantine/core";
import type { components } from "@/types/api";

type Owner = components["schemas"]["Owner"];
type Channel = components["schemas"]["NotificationChannel"];
type NotificationType = components["schemas"]["NotificationType"];
type TypeOption = components["schemas"]["NotificationTypeOption"];

export type DeliveryFilterValues = {
    user_id?: string | null;
    channel?: Channel | null;
    type?: NotificationType | null;
};

const CHANNELS: { value: Channel; label: string }[] = [
    { value: "in_app", label: "In the app" },
    { value: "email", label: "Email" },
    { value: "telegram", label: "Telegram" },
];

/** The query string for `values`, leaving out what isn't chosen. */
export function deliveryFilterQuery(values: DeliveryFilterValues) {
    return {
        ...(values.user_id ? { user_id: values.user_id } : {}),
        ...(values.channel ? { channel: values.channel } : {}),
        ...(values.type ? { type: values.type } : {}),
    };
}

/**
 * Narrows a list of sent notifications to one person, channel or type. `people` are who can be
 * chosen; `chosen` names the current person when they aren't among them.
 */
export default function NotificationDeliveryFilters({
    people,
    chosen,
    typeOptions,
    values,
    onChange,
}: {
    people: Owner[];
    chosen?: Owner | null;
    typeOptions: TypeOption[];
    values: DeliveryFilterValues;
    onChange: (next: DeliveryFilterValues) => void;
}) {
    const options =
        chosen && !people.some((person) => person.id === chosen.id) ? [chosen, ...people] : people;

    return (
        <Group gap="xs" wrap="wrap">
            <Select
                placeholder="Everyone"
                data={options.map((person) => ({
                    value: person.id,
                    label: `${person.name} (${person.email})`,
                }))}
                value={values.user_id ?? null}
                onChange={(userId) => onChange({ ...values, user_id: userId })}
                searchable
                clearable
                w={{ base: "100%", sm: 260 }}
                aria-label="Person"
            />
            <Select
                placeholder="Every channel"
                data={CHANNELS}
                value={values.channel ?? null}
                onChange={(channel) => onChange({ ...values, channel: channel as Channel | null })}
                clearable
                w={{ base: "100%", sm: 160 }}
                aria-label="Channel"
            />
            <Select
                placeholder="Every notification"
                data={typeOptions.map((option) => ({ value: option.value, label: option.label }))}
                value={values.type ?? null}
                onChange={(type) => onChange({ ...values, type: type as NotificationType | null })}
                clearable
                w={{ base: "100%", sm: 230 }}
                aria-label="Notification"
            />
        </Group>
    );
}
