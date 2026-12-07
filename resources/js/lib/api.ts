import createClient from "openapi-fetch";
import type { paths } from "../types/api";
import { isServerMessage, showServerMessage } from "./messages";

export const api = createClient<paths>({
    baseUrl: window.location.origin,
});

// Any JSON response may carry a `message` for the user. Errors carry a plain string message
// instead, which callers show in their own way, so only the structured shape is shown here.
api.use({
    async onResponse({ response }) {
        if (!response.headers.get("content-type")?.includes("application/json")) return;

        const body: unknown = await response
            .clone()
            .json()
            .catch(() => null);

        if (typeof body === "object" && body !== null && "message" in body) {
            const { message } = body;
            if (isServerMessage(message)) showServerMessage(message);
        }
    },
});
