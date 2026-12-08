import { useForm } from "@inertiajs/react";
import { Box, Button, Group, Loader, Stack, Text, TextInput } from "@mantine/core";
import { useDebouncedValue } from "@mantine/hooks";
import {
    IconArrowRight,
    IconBuildingSkyscraper,
    IconCircleCheck,
    IconCircleX,
} from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { ink, muted, solidButton } from "@/components/Brand";
import RegistrationLayout from "@/layouts/RegistrationLayout";
import { api } from "@/lib/api";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["RegistrationOrganizationProps"];
type OrganizationForm = components["schemas"]["StoreRegistrationOrganization"];

export default function Organization({ platform_domain: platformDomain }: PageProps) {
    const { data, setData, post, processing, errors } = useForm<OrganizationForm>({ name: "" });
    const [name] = useDebouncedValue(data.name.trim(), 300);

    const subdomain = useQuery({
        queryKey: ["registration-subdomain", name],
        enabled: name.length > 0,
        queryFn: async () => {
            const { data: result, error } = await api.GET("/register/subdomain", {
                params: { query: { name } },
                headers: { Accept: "application/json", "X-Requested-With": "XMLHttpRequest" },
            });
            if (error || !result) throw new Error("Couldn't check the name.");

            return result;
        },
    });

    const typing = data.name.trim() !== name;
    const checking = typing || subdomain.isFetching;
    const result = name.length > 0 && !typing ? subdomain.data : undefined;
    const problem = errors.name ?? result?.problem ?? undefined;

    function submit(event: React.FormEvent<HTMLFormElement>) {
        event.preventDefault();
        post("/register/organization");
    }

    return (
        <RegistrationLayout
            step={2}
            title="Name your organization"
            description="Its name becomes the address your team signs in at. You can change the name later, but not the address."
        >
            <form onSubmit={submit}>
                <Stack gap="lg">
                    <TextInput
                        label="Organization name"
                        placeholder="Northwind Traders"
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
                            Your address
                        </Text>
                        <Group gap={0} wrap="nowrap" style={{ overflow: "hidden" }}>
                            <Text ff="monospace" size="sm" c={muted}>
                                https://
                            </Text>
                            <Text
                                ff="monospace"
                                size="sm"
                                fw={700}
                                c={result?.subdomain ? ink : muted}
                                truncate
                            >
                                {result?.subdomain || "your-name"}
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
                        Create organization
                    </Button>
                </Stack>
            </form>
        </RegistrationLayout>
    );
}
