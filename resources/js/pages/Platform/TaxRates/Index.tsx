import { Link, useForm } from "@inertiajs/react";
import {
    Alert,
    Anchor,
    Badge,
    Button,
    Group,
    Modal,
    Paper,
    Select,
    Stack,
    Table,
    Text,
    TextInput,
} from "@mantine/core";
import { IconPlus } from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import PageHeader from "@/components/PageHeader";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformTaxRatesPageProps"];
type Category = PageProps["categories"][number];

function RateForm({ categories, onDone }: { categories: Category[]; onDone: () => void }) {
    const { t } = useTranslation("platform");
    const form = useForm({
        region: "MV",
        category: categories[0]?.value ?? "general",
        name: "",
        rate: "",
        starts_on: "",
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(url.POST("/platform/tax-rates"), { preserveScroll: true, onSuccess: onDone });
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <Group grow align="flex-start">
                    <TextInput
                        label={t("taxes.region")}
                        description={t("taxes.regionHint")}
                        required
                        data-autofocus
                        maxLength={2}
                        value={form.data.region}
                        onChange={(event) => form.setData("region", event.currentTarget.value)}
                        error={form.errors.region}
                    />
                    <Select
                        label={t("taxes.category")}
                        description={t("taxes.categoryHint")}
                        required
                        allowDeselect={false}
                        data={categories.map((category) => ({
                            value: category.value,
                            label: category.label,
                        }))}
                        value={form.data.category}
                        onChange={(value) =>
                            value && form.setData("category", value as Category["value"])
                        }
                        error={form.errors.category}
                    />
                </Group>
                <Group grow align="flex-start">
                    <TextInput
                        label={t("taxes.name")}
                        placeholder={t("taxes.namePlaceholder")}
                        required
                        maxLength={50}
                        value={form.data.name}
                        onChange={(event) => form.setData("name", event.currentTarget.value)}
                        error={form.errors.name}
                    />
                    <TextInput
                        label={t("taxes.rate")}
                        placeholder={t("taxes.ratePlaceholder")}
                        rightSection="%"
                        required
                        value={form.data.rate}
                        onChange={(event) => form.setData("rate", event.currentTarget.value)}
                        error={form.errors.rate}
                    />
                </Group>
                <TextInput
                    type="date"
                    label={t("taxes.startsOn")}
                    description={t("taxes.startsOnHint")}
                    required
                    value={form.data.starts_on}
                    onChange={(event) => form.setData("starts_on", event.currentTarget.value)}
                    error={form.errors.starts_on}
                />
                <Group justify="flex-end">
                    <Button type="submit" loading={form.processing}>
                        {t("taxes.addRate")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

/** The tax charged in each region on each category of organization. */
export default function PlatformTaxRatesIndex({
    charges_tax: chargesTax,
    rates,
    categories,
}: PageProps) {
    const { t } = useTranslation("platform");
    const [adding, setAdding] = useState(false);
    const categoryLabel = (value: Category["value"]) =>
        categories.find((category) => category.value === value)?.label ?? value;

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("taxes.title")}
                description={t("taxes.description")}
                actions={
                    <Button leftSection={<IconPlus size={16} />} onClick={() => setAdding(true)}>
                        {t("taxes.addRate")}
                    </Button>
                }
            />

            {!chargesTax && (
                <Alert variant="light" color="orange">
                    {t("taxes.notCharged")}{" "}
                    <Anchor component={Link} href={url.GET("/platform/settings")} size="sm">
                        {t("taxes.openSettings")}
                    </Anchor>
                </Alert>
            )}

            <Paper withBorder radius="sm">
                <Table.ScrollContainer minWidth={640}>
                    <Table verticalSpacing="sm" horizontalSpacing="md">
                        <Table.Thead>
                            <Table.Tr>
                                <Table.Th>{t("taxes.region")}</Table.Th>
                                <Table.Th>{t("taxes.category")}</Table.Th>
                                <Table.Th>{t("taxes.name")}</Table.Th>
                                <Table.Th>{t("taxes.rate")}</Table.Th>
                                <Table.Th>{t("taxes.inForce")}</Table.Th>
                            </Table.Tr>
                        </Table.Thead>
                        <Table.Tbody>
                            {rates.map((rate) => (
                                <Table.Tr key={rate.id}>
                                    <Table.Td>{rate.region}</Table.Td>
                                    <Table.Td>{categoryLabel(rate.category)}</Table.Td>
                                    <Table.Td>{rate.name}</Table.Td>
                                    <Table.Td>{rate.rate}%</Table.Td>
                                    <Table.Td>
                                        <Group gap="xs" wrap="nowrap">
                                            <Text size="sm" style={{ whiteSpace: "nowrap" }}>
                                                {rate.valid_until
                                                    ? t("taxes.fromUntil", {
                                                          from: formatDate(rate.valid_from),
                                                          until: formatDate(rate.valid_until),
                                                      })
                                                    : t("taxes.from", {
                                                          from: formatDate(rate.valid_from),
                                                      })}
                                            </Text>
                                            {rate.current && (
                                                <Badge variant="light" color="teal">
                                                    {t("taxes.current")}
                                                </Badge>
                                            )}
                                        </Group>
                                    </Table.Td>
                                </Table.Tr>
                            ))}
                        </Table.Tbody>
                    </Table>
                </Table.ScrollContainer>
            </Paper>

            <Modal opened={adding} onClose={() => setAdding(false)} title={t("taxes.addRate")}>
                {adding && <RateForm categories={categories} onDone={() => setAdding(false)} />}
            </Modal>
        </Stack>
    );
}
