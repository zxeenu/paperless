import { useForm } from "@inertiajs/react";
import { Button, PasswordInput, Stack, TextInput } from "@mantine/core";
import { IconArrowRight, IconLock, IconMail, IconUser } from "@tabler/icons-react";
import { solidButton } from "@/components/Brand";
import RegistrationLayout from "@/layouts/RegistrationLayout";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["RegistrationAccountProps"];
type AccountForm = components["schemas"]["StoreRegistration"] & { password_confirmation: string };

export default function Account({ name, email }: PageProps) {
    const { data, setData, post, processing, errors, reset } = useForm<AccountForm>({
        name: name ?? "",
        email: email ?? "",
        password: "",
        password_confirmation: "",
    });

    function submit(event: React.FormEvent<HTMLFormElement>) {
        event.preventDefault();
        post("/register", { onFinish: () => reset("password", "password_confirmation") });
    }

    return (
        <RegistrationLayout
            step={0}
            title="Create your account"
            description="You'll be your organization's first admin, and can invite your team after."
        >
            <form onSubmit={submit}>
                <Stack gap="md">
                    <TextInput
                        label="Your name"
                        placeholder="Ada Lovelace"
                        leftSection={<IconUser size={16} />}
                        autoComplete="name"
                        required
                        data-autofocus
                        value={data.name}
                        onChange={(event) => setData("name", event.currentTarget.value)}
                        error={errors.name}
                    />
                    <TextInput
                        label="Work email"
                        placeholder="you@example.com"
                        leftSection={<IconMail size={16} />}
                        type="email"
                        autoComplete="email"
                        required
                        value={data.email}
                        onChange={(event) => setData("email", event.currentTarget.value)}
                        error={errors.email}
                    />
                    <PasswordInput
                        label="Password"
                        placeholder="At least 8 characters"
                        leftSection={<IconLock size={16} />}
                        autoComplete="new-password"
                        required
                        value={data.password}
                        onChange={(event) => setData("password", event.currentTarget.value)}
                        error={errors.password}
                    />
                    <PasswordInput
                        label="Confirm password"
                        leftSection={<IconLock size={16} />}
                        autoComplete="new-password"
                        required
                        value={data.password_confirmation}
                        onChange={(event) =>
                            setData("password_confirmation", event.currentTarget.value)
                        }
                        error={errors.password_confirmation}
                    />
                    <Button
                        type="submit"
                        fullWidth
                        radius="xl"
                        size="md"
                        mt="xs"
                        loading={processing}
                        style={solidButton}
                        rightSection={<IconArrowRight size={16} />}
                    >
                        Email me a code
                    </Button>
                </Stack>
            </form>
        </RegistrationLayout>
    );
}
