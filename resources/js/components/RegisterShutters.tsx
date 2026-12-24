import { Link, usePage } from "@inertiajs/react";
import { Anchor, Box, Button, Group, Progress, Stack, Text, ThemeIcon, Title } from "@mantine/core";
import { IconArrowLeft, IconCheck, IconLock } from "@tabler/icons-react";
import { type ReactNode, useEffect, useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import { fixedInk, green, ink, muted } from "@/components/Brand";
import RegistrationAccountForm from "@/components/RegistrationAccountForm";
import RegistrationCodeForm from "@/components/RegistrationCodeForm";
import RegistrationOrganizationForm from "@/components/RegistrationOrganizationForm";
import Shutters from "@/components/Shutters";
import { language } from "@/i18n";
import { isServerMessage, showServerMessage } from "@/lib/messages";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type Step = components["schemas"]["RegistrationStep"];

const order: Step["step"][] = ["account", "verify", "organization"];
/** As on the landing page: Thaana's marks need taller lines and normal letter spacing. */
const thaana = language === "dv";

/** What signing up leads to, and its steps with the current one marked. */
function About({ current }: { current: number }) {
    const { t } = useTranslation("public");
    const steps = [
        {
            title: t("registrationLayout.yourAccount"),
            description: t("registrationLayout.yourNameEmailAnd"),
        },
        {
            title: t("registrationLayout.confirmYourEmail"),
            description: t("registrationLayout.aSixDigitCode"),
        },
        {
            title: t("registrationLayout.yourOrganization"),
            description: t("registrationLayout.itsNameBecomesIts"),
        },
    ];

    return (
        <>
            <Stack gap="md">
                <Title
                    order={2}
                    c={ink}
                    fz="clamp(2.2rem, 4vw, 3.2rem)"
                    lh={thaana ? 1.5 : 1.05}
                    fw={650}
                    style={{ letterSpacing: thaana ? "normal" : "-.06em" }}
                >
                    {t("registrationLayout.yourDocumentsAtYour")}
                </Title>
                <Text c={muted} fz="lg" lh={1.7} maw={540}>
                    {t("registrationLayout.threeShortStepsThen")}
                </Text>
            </Stack>

            <Stack gap="lg">
                {steps.map((item, index) => {
                    const reached = index <= current;

                    return (
                        <Group
                            key={item.title}
                            gap="md"
                            align="flex-start"
                            wrap="nowrap"
                            aria-current={index === current ? "step" : undefined}
                        >
                            <ThemeIcon
                                size={38}
                                radius="xl"
                                variant="filled"
                                style={{
                                    background: reached ? green : "var(--landing-soft)",
                                    color: reached ? fixedInk : ink,
                                    flexShrink: 0,
                                }}
                            >
                                {index < current ? (
                                    <IconCheck size={18} stroke={2.5} />
                                ) : (
                                    <Text size="sm" fw={700} inherit>
                                        {index + 1}
                                    </Text>
                                )}
                            </ThemeIcon>
                            <Stack gap={4}>
                                <Text fw={700} c={index === current ? ink : muted}>
                                    {item.title}
                                </Text>
                                <Text size="sm" c={muted} lh={1.6}>
                                    {item.description}
                                </Text>
                            </Stack>
                        </Group>
                    );
                })}
            </Stack>

            <Group gap="xs" wrap="nowrap">
                <IconLock size={14} style={{ color: "var(--landing-muted)", flexShrink: 0 }} />
                <Text size="xs" c={muted}>
                    {t("registrationLayout.everySignedCopyIncludes")}
                </Text>
            </Group>
        </>
    );
}

/** The current step's form in its card, under what it asks for. */
function CurrentStep({ step }: { step: Step }) {
    const { t } = useTranslation("public");
    const index = order.indexOf(step.step);

    const { title, description, form }: Record<"title" | "description" | "form", ReactNode> =
        step.step === "account"
            ? {
                  title: t("account.createYourAccount"),
                  description: t("account.youLlBeYour"),
                  form: <RegistrationAccountForm name={step.name} email={step.email} />,
              }
            : step.step === "verify"
              ? {
                    title: t("verify.checkYourEmail"),
                    description: (
                        <Trans
                            t={t}
                            i18nKey="verify.weSentACode"
                            values={{ email: step.email }}
                            components={{ b: <Text span fw={650} c={ink} inherit /> }}
                        />
                    ),
                    form: <RegistrationCodeForm />,
                }
              : {
                    title: t("organization.nameYourOrganization"),
                    description: t("organization.itsNameBecomesThe"),
                    form: (
                        <RegistrationOrganizationForm
                            platformDomain={step.platform_domain}
                            dhivehi={step.dhivehi}
                            agreements={step.agreements}
                        />
                    ),
                };

    return (
        <Stack key={step.step} gap="xl">
            <Stack gap={6}>
                {/* The email step forwards on once confirmed, so later steps go back to the account
                    step, which keeps what was typed. */}
                {index > 0 && (
                    <Button
                        component={Link}
                        href={url.GET("/register")}
                        preserveScroll
                        preserveState
                        variant="subtle"
                        color="gray"
                        size="compact-sm"
                        c={ink}
                        w="fit-content"
                        ml={-8}
                        mb="xs"
                        leftSection={<IconArrowLeft size={16} />}
                    >
                        {t("registrationLayout.back")}
                    </Button>
                )}
                <Text size="xs" fw={700} tt="uppercase" lts={1.2} c={muted}>
                    {t("registrationLayout.stepOf", { step: index + 1, total: order.length })}
                </Text>
                <Progress
                    hiddenFrom="md"
                    value={((index + 1) / order.length) * 100}
                    color="lime"
                    size="sm"
                    radius="xl"
                />
                <Title
                    order={1}
                    fz={30}
                    c={ink}
                    style={{ letterSpacing: thaana ? "normal" : "-.04em" }}
                >
                    {title}
                </Title>
                <Text c={muted}>{description}</Text>
            </Stack>

            <Box
                p={{ base: "lg", md: "xl" }}
                style={{
                    borderRadius: 24,
                    background: "var(--landing-card)",
                    border: "1px solid var(--landing-border)",
                    boxShadow: "0 24px 60px -32px rgba(24, 35, 31, .35)",
                }}
            >
                {form}
            </Box>

            <Text size="sm" c={muted} ta="center">
                {t("registrationLayout.alreadyHaveAnAccount")}{" "}
                <Anchor component={Link} href={url.GET("/login")} c={ink} fw={650} size="sm">
                    {t("registrationLayout.signIn")}
                </Anchor>
            </Text>
        </Stack>
    );
}

/** Signing up over the landing page, one step at a time. */
export default function RegisterShutters({
    step,
    onClose,
}: {
    /** The step that's open, or nothing while it's closed. */
    step: Step | null;
    onClose: () => void;
}) {
    const { t } = useTranslation("public");
    const { flash } = usePage();
    // Closing takes the step away at once; the last one stays in view while the halves slide out,
    // and keeps what was typed should they open again.
    const [shown, setShown] = useState(step);
    if (step && step !== shown) setShown(step);
    const opened = step !== null;

    useEffect(() => {
        if (opened && isServerMessage(flash.message)) showServerMessage(flash.message);
    }, [flash, opened]);

    return (
        <Shutters
            opened={opened}
            onClose={onClose}
            label={t("registrationLayout.createYourOrganization2")}
            about={shown && <About current={order.indexOf(shown.step)} />}
            narrow={
                shown && (
                    <Box pb="xl">
                        <CurrentStep step={shown} />
                    </Box>
                )
            }
            keepMounted
        >
            {shown && <CurrentStep step={shown} />}
        </Shutters>
    );
}
