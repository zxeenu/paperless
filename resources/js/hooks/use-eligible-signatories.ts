import { useDebouncedValue } from "@mantine/hooks";
import { useQuery } from "@tanstack/react-query";
import i18n from "@/i18n";
import { api, JSON_HEADERS } from "@/lib/api";

/** The organization's members who can sign, searched by name or email as `search` is typed. */
export function useEligibleSignatories(search: string, { enabled = true } = {}) {
    const [debouncedSearch] = useDebouncedValue(search.trim(), 250);

    return useQuery({
        queryKey: ["eligible-signatories", debouncedSearch],
        enabled,
        queryFn: async () => {
            const { data, error } = await api.GET("/eligible-signatories", {
                params: { query: { search: debouncedSearch || undefined, page: 1 } },
                headers: JSON_HEADERS,
            });
            if (error) throw new Error(error.message);
            if (!data) {
                throw new Error(
                    i18n.t("workflows:electronicSignatureWorkflowBuilder.couldNotLoadEligible"),
                );
            }

            return data.signatories;
        },
        staleTime: 30_000,
        retry: 1,
    });
}
