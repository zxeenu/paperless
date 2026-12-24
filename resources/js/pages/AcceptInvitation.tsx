import { Link, useForm } from "@inertiajs/react";
import {
    Alert,
    Anchor,
    Box,
    Button,
    Container,
    Paper,
    PasswordInput,
    Stack,
    Text,
    TextInput,
    Title,
} from "@mantine/core";
import { IconAlertCircle, IconLanguage, IconLock, IconMail, IconUser } from "@tabler/icons-react";
import type { FormEvent } from "react";
import { useTranslation } from "react-i18next";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import LegalAgreement from "@/components/LegalAgreement";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["AcceptInvitationPageProps"];
type Invitation = NonNullable<PageProps["invitation"]>;

function AcceptForm({ token, invitation }: { token: string; invitation: Invitation }) {
    const { t } = useTranslation("public");
    const { t: tCommon } = useTranslation();

    const form = useForm({
        name: "",
        password: "",
        password_confirmation: "",
        current_password: "",
        aliases: invitation.aliases.map((field) => ({ code: field.code, name: "" })),
        accept_legal: false,
    });
    const errors = form.errors as Record<string, string | undefined>;

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(url.POST("/invitations/{token}", { params: { path: { token } } }));
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                {errors.invitation && (
                    <Alert color="red" icon={<IconAlertCircle size={16} />}>
                        {errors.invitation}
                    </Alert>
                )}
                <TextInput
                    type="email"
                    label={t("acceptInvitation.emailAddress")}
                    leftSection={<IconMail size={16} />}
                    autoComplete="username"
                    readOnly
                    value={invitation.email}
                />
                {invitation.has_account ? (
                    <>
                        <Text size="sm">{t("acceptInvitation.youAlreadyHaveA")}</Text>
                        <PasswordInput
                            label={t("acceptInvitation.password")}
                            leftSection={<IconLock size={16} />}
                            autoComplete="current-password"
                            required
                            data-autofocus
                            value={form.data.current_password}
                            onChange={(event) =>
                                form.setData("current_password", event.currentTarget.value)
                            }
                            error={form.errors.current_password}
                        />
                        <Anchor component={Link} href={url.GET("/forgot-password")} size="sm">
                            {t("login.forgotPassword")}
                        </Anchor>
                    </>
                ) : (
                    <>
                        <TextInput
                            label={t("acceptInvitation.yourName")}
                            description={t("acceptInvitation.asOthersInThe")}
                            leftSection={<IconUser size={16} />}
                            autoComplete="name"
                            required
                            data-autofocus
                            value={form.data.name}
                            onChange={(event) => form.setData("name", event.currentTarget.value)}
                            error={form.errors.name}
                        />
                        {invitation.aliases.map((field, index) => (
                            <TextInput
                                key={field.code}
                                label={tCommon("aliasesForm.nameIn", {
                                    language: field.language,
                                    native: field.native_name,
                                })}
                                description={
                                    index === 0
                                        ? t("acceptInvitation.namesInOtherLanguages", {
                                              organization: invitation.organization,
                                          })
                                        : undefined
                                }
                                leftSection={<IconLanguage size={16} />}
                                dir={field.direction}
                                maxLength={255}
                                required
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
                                error={errors[`aliases.${field.code}`]}
                            />
                        ))}
                        <PasswordInput
                            label={t("acceptInvitation.password")}
                            leftSection={<IconLock size={16} />}
                            autoComplete="new-password"
                            required
                            value={form.data.password}
                            onChange={(event) =>
                                form.setData("password", event.currentTarget.value)
                            }
                            error={form.errors.password}
                        />
                        <PasswordInput
                            label={t("acceptInvitation.confirmPassword")}
                            leftSection={<IconLock size={16} />}
                            autoComplete="new-password"
                            required
                            value={form.data.password_confirmation}
                            onChange={(event) =>
                                form.setData("password_confirmation", event.currentTarget.value)
                            }
                        />
                    </>
                )}
                <LegalAgreement
                    agreements={invitation.agreements}
                    checked={form.data.accept_legal}
                    onChange={(checked) => form.setData("accept_legal", checked)}
                    error={form.errors.accept_legal}
                />
                <Button
                    type="submit"
                    fullWidth
                    loading={form.processing}
                    disabled={invitation.agreements.length > 0 && !form.data.accept_legal}
                >
                    {invitation.has_account
                        ? t("acceptInvitation.join")
                        : t("acceptInvitation.createMyAccount")}
                </Button>
            </Stack>
        </form>
    );
}

export default function AcceptInvitation({ token, invitation }: PageProps) {
    const { t } = useTranslation("public");

    return (
        <>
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
                        <Title order={2} ta="center">
                            {invitation
                                ? t("acceptInvitation.join2", {
                                      organization: invitation.organization,
                                  })
                                : t("acceptInvitation.invitation")}
                        </Title>
                        <Text c="dimmed" size="sm" ta="center">
                            {invitation
                                ? t("acceptInvitation.youVeBeenInvited")
                                : t("acceptInvitation.thisInvitationCanT")}
                        </Text>
                    </Stack>

                    {invitation ? (
                        <Paper withBorder shadow="sm" radius="md" p="xl">
                            <AcceptForm token={token} invitation={invitation} />
                        </Paper>
                    ) : (
                        <Button component={Link} href={url.GET("/login")} variant="default">
                            {t("acceptInvitation.goToSignIn")}
                        </Button>
                    )}
                </Stack>
            </Container>
        </>
    );
}
