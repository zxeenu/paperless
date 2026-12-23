import { router } from "@inertiajs/react";
import {
    createFinalURL,
    createQuerySerializer,
    defaultPathSerializer,
    type ParamsOption,
} from "openapi-fetch";
import type { paths } from "../types/api";

type Method = "get" | "post" | "put" | "patch" | "delete";

/** The routes answering `M`: `{ get?: never }` marks a path without one. */
type PathsWith<M extends Method> = {
    [P in keyof paths]: paths[P] extends { [K in M]: infer Operation }
        ? [Operation] extends [never | undefined]
            ? never
            : P
        : never;
}[keyof paths];

/** `{ params: { path, query } }`, required when the route has placeholders, as `api.GET` takes it. */
type Init<Operation> = Pick<ParamsOption<Operation>, "params" & keyof ParamsOption<Operation>>;
type InitArgument<Operation> =
    // biome-ignore lint/complexity/noBannedTypes: `{}` here is "an object with nothing required".
    {} extends Init<Operation> ? [init?: Init<Operation>] : [init: Init<Operation>];

const querySerializer = createQuerySerializer();

function builder<M extends Method>(_method: M) {
    return <P extends PathsWith<M>>(
        path: P,
        ...[init]: InitArgument<paths[P][M & keyof paths[P]]>
    ): string => {
        const params =
            (init as { params?: { path?: object; query?: object } } | undefined)?.params ?? {};

        return createFinalURL(path, {
            baseUrl: "",
            params: params as { path?: Record<string, unknown>; query?: Record<string, unknown> },
            querySerializer,
            pathSerializer: defaultPathSerializer,
        });
    };
}

/**
 * The URL of one of the app's routes, typed and filled the way `api` fills it, for links,
 * `router` visits and forms: `url.GET("/workflows/{document_workflow}/review", { params: { path:
 * { document_workflow: workflow.id } } })`. A route that doesn't exist, a method it doesn't
 * answer, or a missing or misnamed parameter is a type error, so links follow the server's routes
 * through `npm run types:api`.
 */
export const url = {
    GET: builder("get"),
    POST: builder("post"),
    PUT: builder("put"),
    PATCH: builder("patch"),
    DELETE: builder("delete"),
};

type FilterValue = string | number | boolean | null | undefined;

/**
 * Shows a filtered list at `path`, in place: filters left unset (`null`, `""`, `false`) and the
 * first page stay out of the query string, which keeps `query`'s order.
 */
export function visitFiltered(path: string, query: Record<string, FilterValue>) {
    const data = Object.fromEntries(
        Object.entries(query).filter(
            ([key, value]) =>
                value !== null &&
                value !== undefined &&
                value !== "" &&
                value !== false &&
                !(key === "page" && Number(value) <= 1),
        ),
    );

    router.get(path, data, { preserveState: true, preserveScroll: true, replace: true });
}
