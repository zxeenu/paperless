import { url } from "./url";
export const ok = [
    url.GET("/documents"),
    url.GET("/workflows/{document_workflow}/review", {
        params: { path: { document_workflow: "x" } },
    }),
    url.DELETE("/platform/users/{user}/two-factor", { params: { path: { user: "x" } } }),
];
// @ts-expect-error missing params
url.GET("/workflows/{document_workflow}/review");
// @ts-expect-error wrong name
url.GET("/workflows/{document_workflow}/review", { params: { path: { workflow: "x" } } });
// @ts-expect-error no such route
url.GET("/workflow/{document_workflow}/review", { params: { path: { document_workflow: "x" } } });
// @ts-expect-error review answers GET only
url.DELETE("/workflows/{document_workflow}/review", {
    params: { path: { document_workflow: "x" } },
});
export const q = url.GET("/workflows", { params: { query: { status: "pending" } } });
// @ts-expect-error unknown status
url.GET("/workflows", { params: { query: { status: "nope" } } });
