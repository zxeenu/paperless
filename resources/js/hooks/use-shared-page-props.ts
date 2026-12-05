import type { SharedPageProps } from "@inertiajs/core";
import { usePage } from "@inertiajs/react";
import type { components } from "@/types/api";

type SharedPropsFromOpenApiType = components["schemas"]["SharedPageProps"];
type UltimateSharedProps = SharedPageProps & SharedPropsFromOpenApiType;

export function useSharedPageProps(): UltimateSharedProps {
    return usePage().props as unknown as UltimateSharedProps;
}
