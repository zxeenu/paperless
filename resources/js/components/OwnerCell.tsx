import { Avatar, Box, Group, Text } from "@mantine/core";
import { useTranslation } from "react-i18next";
import type { components } from "@/types/api";

type Owner = components["schemas"]["Owner"];

/** Who owns a document or workflow: their initials, name and email. */
export default function OwnerCell({ owner }: { owner: Owner | null | undefined }) {
    const { t } = useTranslation();

    if (!owner) {
        return (
            <Text size="sm" c="dimmed">
                {t("unknown")}
            </Text>
        );
    }

    return (
        <Group gap="sm" wrap="nowrap">
            <Avatar name={owner.name} color="initials" radius="xl" size={32} />
            <Box style={{ minWidth: 0 }}>
                <Text size="sm" fw={500} lineClamp={1}>
                    {owner.name}
                </Text>
                <Text size="xs" c="dimmed" lineClamp={1}>
                    {owner.email}
                </Text>
            </Box>
        </Group>
    );
}
