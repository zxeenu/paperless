import { router } from "@inertiajs/react";
import { Button, Group, Modal, Select, Stack, Text, Textarea } from "@mantine/core";
import { useDebouncedValue } from "@mantine/hooks";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { api } from "@/lib/api";
import type { components } from "@/types/api";

type Level = components["schemas"]["ApprovalLevel"];
type Approver = components["schemas"]["Approver"];

/** Removing a signatory who hasn't decided, with the reason they and the creator are told. */
export function RemoveSignatoryModal({
    workflowId,
    removing,
    onClose,
}: {
    workflowId: string;
    removing: { approver: Approver; level: Level } | null;
    onClose: () => void;
}) {
    const [reason, setReason] = useState("");
    const [sending, setSending] = useState(false);

    function submit() {
        if (!removing) return;

        router.delete(`/workflows/${workflowId}/signatories/${removing.approver.participant_id}`, {
            data: { reason },
            preserveScroll: true,
            onStart: () => setSending(true),
            onFinish: () => setSending(false),
            onSuccess: () => {
                setReason("");
                onClose();
            },
        });
    }

    return (
        <Modal
            opened={removing !== null}
            onClose={onClose}
            title={removing ? `Remove ${removing.approver.name}?` : undefined}
        >
            {removing && (
                <Stack gap="md">
                    <Text size="sm">
                        {removing.approver.name} won't be asked to sign {removing.level.name}, and
                        their signature boxes are removed. Decisions already made stay. If everyone
                        else in {removing.level.name} has approved, the workflow moves on.
                    </Text>
                    <Textarea
                        label="Reason"
                        description="They and the workflow's creator are told."
                        placeholder="Such as: they've left the organization"
                        autosize
                        minRows={3}
                        maxLength={1000}
                        required
                        value={reason}
                        onChange={(event) => setReason(event.currentTarget.value)}
                    />
                    <Group justify="flex-end">
                        <Button variant="default" onClick={onClose}>
                            Keep them
                        </Button>
                        <Button
                            color="red"
                            loading={sending}
                            disabled={reason.trim() === ""}
                            onClick={submit}
                        >
                            Remove
                        </Button>
                    </Group>
                </Stack>
            )}
        </Modal>
    );
}

/** Adding a member to a level that hasn't finished. Their boxes are placed afterwards. */
export function AddSignatoryModal({
    workflowId,
    level,
    signing,
    onClose,
}: {
    workflowId: string;
    level: Level | null;
    /** Who already signs in the workflow, so they aren't offered again. */
    signing: string[];
    onClose: () => void;
}) {
    const [search, setSearch] = useState("");
    const [debouncedSearch] = useDebouncedValue(search.trim(), 250);
    const [userId, setUserId] = useState<string | null>(null);
    const [sending, setSending] = useState(false);

    const people = useQuery({
        queryKey: ["eligible-signatories", debouncedSearch],
        enabled: level !== null,
        queryFn: async () => {
            const { data, error } = await api.GET("/eligible-signatories", {
                params: { query: { search: debouncedSearch || undefined, page: 1 } },
                headers: { Accept: "application/json", "X-Requested-With": "XMLHttpRequest" },
            });
            if (error || !data) throw new Error("Could not load members.");

            return data.signatories;
        },
    });

    const options = (people.data ?? [])
        .filter((person) => !signing.includes(person.id))
        .map((person) => ({ value: person.id, label: `${person.name} (${person.email})` }));

    function close() {
        setUserId(null);
        setSearch("");
        onClose();
    }

    function submit() {
        if (!level || !userId) return;

        router.post(
            `/workflows/${workflowId}/signatories`,
            { level: level.level, user_id: userId },
            {
                preserveScroll: true,
                onStart: () => setSending(true),
                onFinish: () => setSending(false),
                onSuccess: close,
            },
        );
    }

    return (
        <Modal
            opened={level !== null}
            onClose={close}
            title={level ? `Add a signatory to ${level.name}` : undefined}
        >
            {level && (
                <Stack gap="md">
                    <Text size="sm">
                        {level.status === "active"
                            ? "They're asked to sign straight away, and can once their signature boxes are placed."
                            : "They're told they were added, and asked to sign when this level starts."}
                    </Text>
                    <Select
                        label="Member"
                        placeholder="Search by name or email"
                        searchable
                        searchValue={search}
                        onSearchChange={setSearch}
                        filter={({ options }) => options}
                        data={options}
                        value={userId}
                        onChange={setUserId}
                        nothingFoundMessage={people.isFetching ? "Searching…" : "Nobody found"}
                    />
                    <Group justify="flex-end">
                        <Button variant="default" onClick={close}>
                            Cancel
                        </Button>
                        <Button loading={sending} disabled={!userId} onClick={submit}>
                            Add
                        </Button>
                    </Group>
                </Stack>
            )}
        </Modal>
    );
}
