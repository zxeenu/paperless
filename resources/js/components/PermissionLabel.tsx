import {
    Badge,
    Checkbox,
    Group,
    OverflowList,
    Stack,
    Text,
    Tooltip,
    UnstyledButton,
} from "@mantine/core";
import { IconShieldLock } from "@tabler/icons-react";
import { type MouseEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import { EnglishText } from "@/components/EnglishText";
import i18n from "@/i18n";

const TWO_FACTOR_NOTE = i18n.t("users:permissionLabel.anyoneHoldingThisMust");

/** Marks a permission whose holders must sign in with two-factor. */
export function TwoFactorBadge() {
    const { t } = useTranslation("users");

    return (
        <Tooltip label={TWO_FACTOR_NOTE} multiline w={260} withArrow>
            <Badge
                size="xs"
                variant="light"
                color="orange"
                tt="none"
                leftSection={<IconShieldLock size={10} />}
            >
                {t("permissionLabel.twoFactor")}
            </Badge>
        </Tooltip>
    );
}

/** A permission's name, marked when holding it requires two-factor sign-in. */
export function PermissionLabel({
    permission,
}: {
    permission: { label: string; requires_two_factor: boolean };
}) {
    if (!permission.requires_two_factor) return <EnglishText>{permission.label}</EnglishText>;

    return (
        <Group gap={6} component="span" wrap="nowrap">
            <EnglishText>{permission.label}</EnglishText>
            <TwoFactorBadge />
        </Group>
    );
}

/** Permissions to tick, each named (marked when it needs two-factor) over what it allows. */
export function PermissionChecklist<Name extends string>({
    label,
    description,
    permissions,
    value,
    onChange,
    error,
}: {
    label: string;
    description: string;
    permissions: { name: Name; label: string; description: string; requires_two_factor: boolean }[];
    value: Name[];
    onChange: (value: Name[]) => void;
    error?: string;
}) {
    return (
        <Checkbox.Group
            label={label}
            description={description}
            value={value}
            onChange={(names) => onChange(names as Name[])}
            error={error}
        >
            <Stack gap="xs" mt="xs">
                {permissions.map((permission) => (
                    <Checkbox
                        key={permission.name}
                        value={permission.name}
                        label={<PermissionLabel permission={permission} />}
                        description={<EnglishText>{permission.description}</EnglishText>}
                    />
                ))}
            </Stack>
        </Checkbox.Group>
    );
}

/**
 * A permission as a badge in a list. A shield marks one whose holders must sign in with
 * two-factor; hovering says what it allows, and why the shield is there.
 */
export function PermissionBadge({
    permission,
}: {
    permission: { label: string; description: string; requires_two_factor: boolean };
}) {
    return (
        <Tooltip
            label={
                <Stack gap={4}>
                    <Text size="xs">
                        <EnglishText>{permission.description}</EnglishText>
                    </Text>
                    {permission.requires_two_factor && (
                        <Group gap={4} wrap="nowrap" align="flex-start">
                            <IconShieldLock size={12} style={{ flexShrink: 0, marginTop: 2 }} />
                            <Text size="xs">{TWO_FACTOR_NOTE}</Text>
                        </Group>
                    )}
                </Stack>
            }
            multiline
            w={280}
            withArrow
        >
            <Badge
                variant="light"
                color={permission.requires_two_factor ? "orange" : "gray"}
                tt="none"
                leftSection={
                    permission.requires_two_factor ? <IconShieldLock size={12} /> : undefined
                }
            >
                <EnglishText>{permission.label}</EnglishText>
            </Badge>
        </Tooltip>
    );
}

type Permission = { label: string; description: string; requires_two_factor: boolean };

/**
 * A role's or organization's permissions in a table row, kept to two lines: the sensitive ones
 * (those needing two-factor) first, as many as fit, then "+N more" to open the rest in place. One
 * holding every permission says so instead of listing them.
 */
export function PermissionBadges({
    names,
    options,
}: {
    names: string[];
    options: Map<string, Permission>;
}) {
    const { t } = useTranslation("users");
    const [open, setOpen] = useState(false);

    if (options.size > 0 && [...options.keys()].every((name) => names.includes(name))) {
        return (
            <Badge variant="light" color="forest" tt="none">
                {t("permissionBadges.all")}
            </Badge>
        );
    }

    const sensitive = names.filter((name) => options.get(name)?.requires_two_factor);
    const sorted = [...sensitive, ...names.filter((name) => !sensitive.includes(name))];

    const badge = (name: string) => {
        const permission = options.get(name);
        return permission ? (
            <PermissionBadge key={name} permission={permission} />
        ) : (
            <Badge key={name} variant="light" color="gray" tt="none">
                {name}
            </Badge>
        );
    };

    // The rows these sit in open when clicked; this only folds and unfolds the list.
    const toggle = (label: string) => (
        <UnstyledButton
            aria-expanded={open}
            onClick={(event: MouseEvent) => {
                event.stopPropagation();
                setOpen(!open);
            }}
        >
            <Badge variant="outline" color="gray" tt="none" style={{ cursor: "pointer" }}>
                {label}
            </Badge>
        </UnstyledButton>
    );

    if (open) {
        return (
            <Group gap={4}>
                {sorted.map(badge)}
                {toggle(t("permissionBadges.showLess"))}
            </Group>
        );
    }

    return (
        <OverflowList
            // In a narrow table the column is only as wide as its content, which left no room
            // before "+N more" on a phone.
            miw={240}
            data={sorted}
            gap={4}
            maxRows={2}
            renderItem={badge}
            renderOverflow={(rest) => toggle(t("permissionBadges.more", { count: rest.length }))}
        />
    );
}
