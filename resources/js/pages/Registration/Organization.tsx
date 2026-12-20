import { useForm } from "@inertiajs/react";
import { Box, Button, Checkbox, Group, Loader, Stack, Text, TextInput } from "@mantine/core";
import { useDebouncedValue } from "@mantine/hooks";
import {
    IconArrowRight,
    IconBuildingSkyscraper,
    IconCircleCheck,
    IconCircleX,
    IconUser,
} from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { ink, muted, solidButton } from "@/components/Brand";
import RegistrationLayout from "@/layouts/RegistrationLayout";
import { api } from "@/lib/api";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["RegistrationOrganizationProps"];
type OrganizationForm = components["schemas"]["StoreRegistrationOrganization"];

export default function Organization({ platform_domain: platformDomain, dhivehi }: PageProps) {
    const { t } = useTranslation("public");

    const { data, setData, post, processing, errors } = useForm<OrganizationForm>({
        name: "",
        dhivehi: false,
        organization_name_dv: "",
        your_name_dv: "",
        audit_trail_in_dhivehi: true,
        notifications_in_dhivehi: true,
    });
    const [name] = useDebouncedValue(data.name.trim(), 300);

    const subdomain = useQuery({
        queryKey: ["registration-subdomain", name],
        enabled: name.length > 0,
        queryFn: async () => {
            const { data: result, error } = await api.GET("/register/subdomain", {
                params: { query: { name } },
                headers: { Accept: "application/json", "X-Requested-With": "XMLHttpRequest" },
            });
            if (error || !result) throw new Error(t("organization.couldnTCheckThe"));

            return result;
        },
    });

    const typing = data.name.trim() !== name;
    const checking = typing || subdomain.isFetching;
    const result = name.length > 0 && !typing ? subdomain.data : undefined;
    const problem = errors.name ?? result?.problem ?? undefined;

    function submit(event: React.FormEvent<HTMLFormElement>) {
        event.preventDefault();
        post(url.POST("/register/organization"));
    }

    return (
        <RegistrationLayout
            step={2}
            title={t("organization.nameYourOrganization")}
            description={t("organization.itsNameBecomesThe")}
        >
            <form onSubmit={submit}>
                <Stack gap="lg">
                    <TextInput
                        label={t("organization.organizationName")}
                        placeholder={t("organization.northwindTraders")}
                        leftSection={<IconBuildingSkyscraper size={16} />}
                        rightSection={
                            data.name.trim() === "" ? null : checking ? (
                                <Loader size={14} />
                            ) : problem ? (
                                <IconCircleX size={18} color="var(--mantine-color-red-6)" />
                            ) : result ? (
                                <IconCircleCheck size={18} color="var(--mantine-color-green-6)" />
                            ) : null
                        }
                        required
                        data-autofocus
                        maxLength={255}
                        value={data.name}
                        onChange={(event) => setData("name", event.currentTarget.value)}
                        error={!checking && problem}
                    />

                    <Box
                        p="md"
                        style={{
                            borderRadius: "var(--mantine-radius-md)",
                            background: "var(--landing-soft)",
                            border: "1px dashed var(--landing-border)",
                        }}
                    >
                        <Text size="xs" fw={700} tt="uppercase" lts={1.2} c={muted} mb={6}>
                            {t("organization.yourAddress")}
                        </Text>
                        <Group gap={0} wrap="nowrap" style={{ overflow: "hidden" }}>
                            <Text ff="monospace" size="sm" c={muted}>
                                {/* i18n-ignore: the start of an address */}
                                https://
                            </Text>
                            <Text
                                ff="monospace"
                                size="sm"
                                fw={700}
                                c={result?.subdomain ? ink : muted}
                                truncate
                            >
                                {result?.subdomain || t("organization.yourName")}
                            </Text>
                            <Text
                                ff="monospace"
                                size="sm"
                                c={muted}
                                style={{ whiteSpace: "nowrap" }}
                            >
                                .{platformDomain}
                            </Text>
                        </Group>
                    </Box>

                    {dhivehi && (
                        <Stack gap="sm">
                            <Checkbox
                                label={t("organization.alsoWorksIn", {
                                    language: dhivehi.language,
                                    native: dhivehi.native_name,
                                })}
                                description={t("organization.alsoWorksInExplained", {
                                    language: dhivehi.language,
                                })}
                                checked={Boolean(data.dhivehi)}
                                onChange={(event) =>
                                    setData("dhivehi", event.currentTarget.checked)
                                }
                                error={errors.dhivehi}
                            />
                            {data.dhivehi && (
                                <Stack gap="sm" pl="xl">
                                    <TextInput
                                        label={t("organization.organizationNameIn", {
                                            language: dhivehi.language,
                                        })}
                                        leftSection={<IconBuildingSkyscraper size={16} />}
                                        dir={dhivehi.direction}
                                        required
                                        maxLength={255}
                                        value={data.organization_name_dv ?? ""}
                                        onChange={(event) =>
                                            setData(
                                                "organization_name_dv",
                                                event.currentTarget.value,
                                            )
                                        }
                                        error={errors.organization_name_dv}
                                    />
                                    <TextInput
                                        label={t("organization.yourNameIn", {
                                            language: dhivehi.language,
                                        })}
                                        leftSection={<IconUser size={16} />}
                                        dir={dhivehi.direction}
                                        required
                                        maxLength={255}
                                        value={data.your_name_dv ?? ""}
                                        onChange={(event) =>
                                            setData("your_name_dv", event.currentTarget.value)
                                        }
                                        error={errors.your_name_dv}
                                    />
                                    <Checkbox
                                        label={t("organization.auditTrailIn", {
                                            language: dhivehi.language,
                                        })}
                                        checked={Boolean(data.audit_trail_in_dhivehi)}
                                        onChange={(event) =>
                                            setData(
                                                "audit_trail_in_dhivehi",
                                                event.currentTarget.checked,
                                            )
                                        }
                                    />
                                    <Checkbox
                                        label={t("organization.notificationsIn", {
                                            language: dhivehi.language,
                                        })}
                                        checked={Boolean(data.notifications_in_dhivehi)}
                                        onChange={(event) =>
                                            setData(
                                                "notifications_in_dhivehi",
                                                event.currentTarget.checked,
                                            )
                                        }
                                    />
                                    <Text size="xs" c={muted}>
                                        {t("organization.dhivehiSetUpExplained")}
                                    </Text>
                                </Stack>
                            )}
                        </Stack>
                    )}

                    <Button
                        type="submit"
                        fullWidth
                        radius="xl"
                        size="md"
                        loading={processing}
                        disabled={data.name.trim() === "" || checking || Boolean(result?.problem)}
                        style={solidButton}
                        rightSection={<IconArrowRight size={16} />}
                    >
                        {t("organization.createOrganization")}
                    </Button>
                </Stack>
            </form>
        </RegistrationLayout>
    );
}
