import { Link, useForm } from "@inertiajs/react";
import {
    Alert,
    Anchor,
    Box,
    Button,
    Checkbox,
    Container,
    Group,
    Image,
    Paper,
    PasswordInput,
    Stack,
    Text,
    TextInput,
    Title,
} from "@mantine/core";
import { IconArrowLeft, IconLock, IconMail } from "@tabler/icons-react";
import { Trans, useTranslation } from "react-i18next";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import LegalLinks from "@/components/LegalLinks";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type LoginForm = components["schemas"]["Login"];
type PageProps = components["schemas"]["LoginPageProps"];

export default function Login({
    organization_name,
    logo_url,
    welcome_message,
    contact_email,
    registration_open,
    find_organization,
    home_url: homeUrl,
    prefill_email,
    prefill_password,
}: PageProps) {
    const { t } = useTranslation("public");

    const sharedData = useSharedPageProps();
    const defaultData = {
        email: prefill_email ?? "",
        password: prefill_password ?? "",
        remember: prefill_email !== null && prefill_email !== undefined,
    };

    const { data, setData, post, processing, errors } = useForm<LoginForm>(defaultData);

    function submit(event: React.FormEvent<HTMLFormElement>) {
        event.preventDefault();
        // In place of this page, so Back doesn't return to it once signed in.
        post(url.POST("/login"), { replace: true });
    }

    return (
        <>
            <Box
                pos="absolute"
                top="var(--mantine-spacing-md)"
                style={{ insetInlineStart: "var(--mantine-spacing-md)" }}
            >
                <Button
                    component="a"
                    href={homeUrl}
                    variant="subtle"
                    color="gray"
                    size="sm"
                    leftSection={<IconArrowLeft size={16} />}
                >
                    {t("login.home")}
                </Button>
            </Box>

            <Box
                pos="absolute"
                top="var(--mantine-spacing-md)"
                style={{ insetInlineEnd: "var(--mantine-spacing-md)" }}
            >
                <ColorSchemeToggle />
            </Box>

            <Container size={420} my="xl">
                <Stack gap="lg">
                    <Stack align="center" gap="xs">
                        {logo_url && (
                            <Image
                                src={logo_url}
                                alt={organization_name ?? t("login.logo")}
                                h={64}
                                w="auto"
                                fit="contain"
                            />
                        )}
                        <Title order={2}>{t("login.welcomeBack")}</Title>
                        <Text c="dimmed" size="sm">
                            {welcome_message ??
                                (organization_name
                                    ? t("login.signInToS", { organizationName: organization_name })
                                    : t("login.signInToManage"))}
                        </Text>
                    </Stack>

                    {sharedData.status && (
                        <Alert color="green" variant="light">
                            {sharedData.status}
                        </Alert>
                    )}

                    <Paper withBorder shadow="sm" radius="md" p="xl">
                        <form onSubmit={submit}>
                            <Stack gap="md">
                                <TextInput
                                    label={t("login.emailAddress")}
                                    placeholder={t("login.youExampleCom")}
                                    leftSection={<IconMail size={16} />}
                                    type="email"
                                    autoComplete="email"
                                    required
                                    value={data.email}
                                    onChange={(event) =>
                                        setData("email", event.currentTarget.value)
                                    }
                                    error={errors.email}
                                />

                                <PasswordInput
                                    label={t("login.password")}
                                    placeholder={t("login.yourPassword")}
                                    leftSection={<IconLock size={16} />}
                                    autoComplete="current-password"
                                    required
                                    value={data.password}
                                    onChange={(event) =>
                                        setData("password", event.currentTarget.value)
                                    }
                                    error={errors.password}
                                />

                                <Group justify="space-between">
                                    <Checkbox
                                        label={t("login.rememberMe")}
                                        checked={data.remember}
                                        onChange={(event) =>
                                            setData("remember", event.currentTarget.checked)
                                        }
                                    />
                                    <Anchor
                                        component={Link}
                                        href={url.GET("/forgot-password")}
                                        size="sm"
                                    >
                                        {t("login.forgotPassword")}
                                    </Anchor>
                                </Group>

                                <Button type="submit" fullWidth loading={processing}>
                                    {t("login.signIn")}
                                </Button>
                            </Stack>
                        </form>
                    </Paper>

                    {find_organization && (
                        <Text c="dimmed" size="sm" ta="center">
                            {t("login.signingInToYourOrganization")}{" "}
                            <Anchor
                                component={Link}
                                href={url.GET("/find-organization")}
                                size="sm"
                                fw={600}
                            >
                                {t("login.findItsSignIn")}
                            </Anchor>
                        </Text>
                    )}

                    {registration_open && (
                        <Text c="dimmed" size="sm" ta="center">
                            {t("login.newHere")}{" "}
                            <Anchor component={Link} href={url.GET("/register")} size="sm" fw={600}>
                                {t("login.createYourOrganization")}
                            </Anchor>
                        </Text>
                    )}

                    {contact_email && (
                        <Text c="dimmed" size="xs" ta="center">
                            <Trans
                                t={t}
                                i18nKey="login.needHelp"
                                values={{ email: contact_email }}
                                components={{
                                    link: <Anchor href={`mailto:${contact_email}`} size="xs" />,
                                }}
                            />
                        </Text>
                    )}

                    <LegalLinks justify="center" />
                </Stack>
            </Container>
        </>
    );
}
