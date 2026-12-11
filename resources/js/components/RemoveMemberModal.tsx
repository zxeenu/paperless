import { router } from "@inertiajs/react";
import {
    Alert,
    Anchor,
    Badge,
    Button,
    Group,
    Loader,
    Modal,
    Select,
    Stack,
    Text,
} from "@mantine/core";
import { useDebouncedValue } from "@mantine/hooks";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { api } from "@/lib/api";
import type { components } from "@/types/api";

type PendingSignature = components["schemas"]["PendingSignature"];

const JSON_HEADERS = { Accept: "application/json", "X-Requested-With": "XMLHttpRequest" };

/**
 * Removing a member from the organization. Running workflows they still have to sign are listed
 * first, each with a member to sign in their place; any left empty keep waiting on them.
 */
export default function RemoveMemberModal({
    member,
    onClose,
}: {
    member: { id: string; name: string } | null;
    onClose: () => void;
}) {
    const [replacements, setReplacements] = useState<Record<string, string>>({});
    const [sending, setSending] = useState(false);

    const pending = useQuery({
        queryKey: ["pending-signatures", member?.id],
        enabled: member !== null,
        queryFn: async () => {
            const { data, error } = await api.GET("/users/{user}/pending-signatures", {
                params: { path: { user: member?.id ?? "" } },
                headers: JSON_HEADERS,
            });
            if (error || !data) throw new Error("Could not load their workflows.");

            return data.signatures;
        },
    });

    function close() {
        setReplacements({});
        onClose();
    }

    function submit() {
        if (!member) return;

        router.delete(`/users/${member.id}/membership`, {
            data: {
                replacements: Object.entries(replacements).map(([participant_id, user_id]) => ({
                    participant_id,
                    user_id,
                })),
            },
            preserveScroll: true,
            onStart: () => setSending(true),
            onFinish: () => setSending(false),
            onSuccess: close,
        });
    }

    const signatures = pending.data ?? [];
    const leftWaiting = signatures.filter((signature) => !replacements[signature.participant_id]);

    return (
        <Modal
            opened={member !== null}
            onClose={close}
            size="lg"
            title={member ? `Remove ${member.name} from the organization?` : undefined}
        >
            {member && (
                <Stack gap="md">
                    <Text size="sm">
                        They lose access straight away, and their roles and permissions here are
                        deactivated. Their account and any other organizations they belong to are
                        untouched.
                    </Text>

                    {pending.isPending && <Loader size="sm" />}
                    {pending.isError && (
                        <Alert color="red">
                            Could not load the workflows they still have to sign.
                        </Alert>
                    )}

                    {signatures.length > 0 && (
                        <Stack gap="sm">
                            <Text size="sm" fw={500}>
                                {member.name} still has to sign{" "}
                                {signatures.length === 1
                                    ? "a running workflow"
                                    : `${signatures.length} running workflows`}
                                . Choose who signs in their place.
                            </Text>
                            {signatures.map((signature) => (
                                <ReplacementRow
                                    key={signature.participant_id}
                                    signature={signature}
                                    excluded={member.id}
                                    value={replacements[signature.participant_id] ?? null}
                                    onChange={(userId) =>
                                        setReplacements((current) => {
                                            const next = { ...current };
                                            if (userId) next[signature.participant_id] = userId;
                                            else delete next[signature.participant_id];

                                            return next;
                                        })
                                    }
                                />
                            ))}
                            {leftWaiting.length > 0 && (
                                <Alert color="orange">
                                    {leftWaiting.length === 1
                                        ? "One workflow will wait on them"
                                        : `${leftWaiting.length} workflows will wait on them`}{" "}
                                    and can't move on until someone adds a signatory in their place,
                                    or removes them, from its approvals page.
                                </Alert>
                            )}
                        </Stack>
                    )}

                    <Group justify="flex-end">
                        <Button variant="default" onClick={close}>
                            Cancel
                        </Button>
                        <Button
                            color="red"
                            loading={sending}
                            disabled={pending.isPending}
                            onClick={submit}
                        >
                            {Object.keys(replacements).length > 0 ? "Replace and remove" : "Remove"}
                        </Button>
                    </Group>
                </Stack>
            )}
        </Modal>
    );
}

function ReplacementRow({
    signature,
    excluded,
    value,
    onChange,
}: {
    signature: PendingSignature;
    excluded: string;
    value: string | null;
    onChange: (userId: string | null) => void;
}) {
    return (
        <Stack gap={4}>
            <Group gap="xs" wrap="nowrap">
                <Anchor
                    href={`/workflows/${signature.workflow_id}/approvals`}
                    size="sm"
                    fw={500}
                    target="_blank"
                >
                    {signature.workflow_name}
                </Anchor>
                <Text size="xs" c="dimmed">
                    {signature.level_name}
                </Text>
                {signature.active && (
                    <Badge size="xs" variant="light" color="blue">
                        Their turn now
                    </Badge>
                )}
            </Group>
            {signature.can_replace ? (
                <MemberSelect excluded={excluded} value={value} onChange={onChange} />
            ) : (
                <Text size="xs" c="dimmed">
                    You can't change this workflow's signatories, so it will wait on them.
                </Text>
            )}
        </Stack>
    );
}

function MemberSelect({
    excluded,
    value,
    onChange,
}: {
    excluded: string;
    value: string | null;
    onChange: (userId: string | null) => void;
}) {
    const [search, setSearch] = useState("");
    const [debouncedSearch] = useDebouncedValue(search.trim(), 250);
    const [chosen, setChosen] = useState<{ value: string; label: string } | null>(null);

    const people = useQuery({
        queryKey: ["eligible-signatories", debouncedSearch],
        queryFn: async () => {
            const { data, error } = await api.GET("/eligible-signatories", {
                params: { query: { search: debouncedSearch || undefined, page: 1 } },
                headers: JSON_HEADERS,
            });
            if (error || !data) throw new Error("Could not load members.");

            return data.signatories;
        },
    });

    const options = (people.data ?? [])
        .filter((person) => person.id !== excluded)
        .map((person) => ({ value: person.id, label: `${person.name} (${person.email})` }));
    if (chosen && !options.some((option) => option.value === chosen.value)) options.unshift(chosen);

    return (
        <Select
            size="xs"
            placeholder="Leave them in place"
            searchable
            clearable
            data={options}
            value={value}
            searchValue={search}
            onSearchChange={setSearch}
            nothingFoundMessage={people.isFetching ? "Searching…" : "No members found"}
            onChange={(userId, option) => {
                setChosen(userId ? option : null);
                onChange(userId);
            }}
        />
    );
}
