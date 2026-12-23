import { Select, type SelectProps } from "@mantine/core";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useEligibleSignatories } from "@/hooks/use-eligible-signatories";

type Option = { value: string; label: string };

/**
 * Searching the organization's members for someone to sign, leaving out `excluded`. The chosen
 * member stays among the options when a later search doesn't find them.
 */
export default function MemberSelect({
    excluded,
    enabled,
    value,
    onChange,
    nothingFound,
    ...props
}: {
    excluded: string[];
    enabled?: boolean;
    value: string | null;
    onChange: (userId: string | null) => void;
    nothingFound: string;
} & Omit<
    SelectProps,
    "data" | "value" | "onChange" | "searchable" | "searchValue" | "onSearchChange"
>) {
    const { t } = useTranslation("common");

    const [search, setSearch] = useState("");
    const [chosen, setChosen] = useState<Option | null>(null);
    const people = useEligibleSignatories(search, { enabled });

    const options: Option[] = (people.data ?? [])
        .filter((person) => !excluded.includes(person.id))
        .map((person) => ({ value: person.id, label: `${person.name} (${person.email})` }));
    if (chosen && !options.some((option) => option.value === chosen.value)) options.unshift(chosen);

    return (
        <Select
            {...props}
            searchable
            searchValue={search}
            onSearchChange={setSearch}
            data={options}
            value={value}
            onChange={(userId, option) => {
                setChosen(userId ? option : null);
                onChange(userId);
            }}
            nothingFoundMessage={people.isFetching ? t("searching") : nothingFound}
        />
    );
}
