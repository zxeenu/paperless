import {
    Avatar,
    Badge,
    Group,
    Paper,
    SimpleGrid,
    Stack,
    Text,
    ThemeIcon,
    Title,
} from "@mantine/core";
import {
    IconCircleCheck,
    IconCircleDashed,
    IconClockHour4,
    IconKey,
    IconShieldLock,
    IconShieldStar,
} from "@tabler/icons-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { EnglishText } from "@/components/EnglishText";
import PageHeader from "@/components/PageHeader";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["ProfilePageProps"];
type AbilitySource = components["schemas"]["AbilitySource"];

function initials(name: string) {
    return name
        .split(/\s+/)
        .map((part) => part[0])
        .slice(0, 2)
        .join("")
        .toUpperCase();
}

function Detail({ label, children }: { label: string; children: ReactNode }) {
    return (
        <Stack gap={2}>
            <Text size="xs" c="dimmed" tt="uppercase" fw={600}>
                {label}
            </Text>
            <Text size="sm" component="div">
                {children}
            </Text>
        </Stack>
    );
}

function SourceBadge({ source }: { source: AbilitySource }) {
    const { t } = useTranslation("settings");

    if (source.kind === "platform_admin") {
        return (
            <Badge
                variant="light"
                color="violet"
                tt="none"
                leftSection={<IconShieldStar size={12} />}
            >
                {t("show.platformAdmin")}
            </Badge>
        );
    }

    const until = source.expires_at ? ` until ${formatDate(source.expires_at)}` : "";
    const temporary = Boolean(source.expires_at);

    return (
        <Badge
            variant="light"
            color={temporary ? "yellow" : "gray"}
            tt="none"
            leftSection={
                temporary ? (
                    <IconClockHour4 size={12} />
                ) : source.kind === "role" ? (
                    <IconShieldLock size={12} />
                ) : (
                    <IconKey size={12} />
                )
            }
        >
            {source.kind === "role"
                ? t("show.role", { name: source.name })
                : t("show.grantedDirectly")}
            {until}
        </Badge>
    );
}

export default function ProfileShow(props: PageProps) {
    const { t } = useTranslation("settings");

    const { user, organization } = props;

    return (
        <Stack gap="lg">
            <PageHeader title={t("show.title")} description={t("show.yourAccountAndWhat")} />

            <Paper withBorder radius="sm" p="lg">
                <Group gap="lg" align="flex-start" wrap="nowrap">
                    <Avatar size={64} radius="xl" color="forest">
                        {initials(user.name)}
                    </Avatar>
                    <Stack gap="md" style={{ flex: 1 }}>
                        <Group gap="xs">
                            <Title order={3}>{user.name}</Title>
                            {user.platform_admin && (
                                <Badge
                                    variant="light"
                                    color="violet"
                                    leftSection={<IconShieldStar size={12} />}
                                >
                                    {t("show.platformAdmin")}
                                </Badge>
                            )}
                        </Group>
                        <SimpleGrid cols={{ base: 1, sm: 2, md: 4 }} spacing="lg">
                            <Detail label={t("show.email")}>
                                <Group gap={6} wrap="nowrap">
                                    {user.email}
                                    {!user.email_verified && (
                                        <Badge size="xs" color="orange" variant="light">
                                            {t("show.unverified")}
                                        </Badge>
                                    )}
                                </Group>
                            </Detail>
                            <Detail label={t("show.memberSince")}>
                                {formatDate(user.joined_at)}
                            </Detail>
                            <Detail label={t("show.thisOrganization")}>
                                {organization.name}
                                <Text size="xs" c="dimmed">
                                    {t("show.joined", {
                                        joinedAt: formatDate(organization.joined_at),
                                    })}
                                </Text>
                            </Detail>
                            <Detail label={t("show.organizations")}>
                                {props.organizations.join(", ") || t("show.none")}
                            </Detail>
                        </SimpleGrid>
                    </Stack>
                </Group>
            </Paper>

            <Paper withBorder radius="sm" p="lg">
                <Stack gap="md">
                    <div>
                        <Title order={4}>{t("show.whatYouCanDo")}</Title>
                        <Text size="xs" c="dimmed">
                            {t("show.inAndWhereEach", { name: organization.name })}
                        </Text>
                    </div>

                    {props.abilities.length === 0 ? (
                        <Text size="sm" c="dimmed">
                            {t("show.youHaveNoExtra")}
                        </Text>
                    ) : (
                        props.abilities.map((ability) => (
                            <Group
                                key={ability.permission}
                                justify="space-between"
                                align="flex-start"
                                wrap="nowrap"
                            >
                                <Group gap="sm" align="flex-start" wrap="nowrap">
                                    <ThemeIcon variant="light" color="green" radius="xl">
                                        <IconCircleCheck size={16} />
                                    </ThemeIcon>
                                    <div>
                                        <Text size="sm" fw={500}>
                                            <EnglishText>{ability.label}</EnglishText>
                                        </Text>
                                        <Text size="xs" c="dimmed">
                                            <EnglishText>{ability.description}</EnglishText>
                                        </Text>
                                    </div>
                                </Group>
                                <Group gap={4} justify="flex-end">
                                    {ability.sources.map((source, index) => (
                                        <SourceBadge
                                            // biome-ignore lint/suspicious/noArrayIndexKey: sources have no id and never reorder
                                            key={index}
                                            source={source}
                                        />
                                    ))}
                                </Group>
                            </Group>
                        ))
                    )}
                </Stack>
            </Paper>

            {props.missing.length > 0 && (
                <Paper withBorder radius="sm" p="lg">
                    <Stack gap="md">
                        <div>
                            <Title order={4}>{t("show.notAvailableToYou")}</Title>
                            <Text size="xs" c="dimmed">
                                {t("show.askAnOrganizationAdmin")}
                            </Text>
                        </div>
                        {props.missing.map((ability) => (
                            <Group
                                key={ability.permission}
                                gap="sm"
                                align="flex-start"
                                wrap="nowrap"
                            >
                                <ThemeIcon variant="light" color="gray" radius="xl">
                                    <IconCircleDashed size={16} />
                                </ThemeIcon>
                                <div>
                                    <Text size="sm" c="dimmed" fw={500}>
                                        <EnglishText>{ability.label}</EnglishText>
                                    </Text>
                                    <Text size="xs" c="dimmed">
                                        <EnglishText>{ability.description}</EnglishText>
                                    </Text>
                                </div>
                            </Group>
                        ))}
                    </Stack>
                </Paper>
            )}
        </Stack>
    );
}
