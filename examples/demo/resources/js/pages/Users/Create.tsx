import type { FormEvent } from 'react';

import Layout from '../../components/Layout';
import type { PageProps } from '../../types/generated/pages';
import { useForm } from '../../types/generated/react';
import { users } from '../../types/generated/routes';

export default function Create(_props: PageProps<'Users/Create'>) {
    // The data's type comes from the route: `users.store()` validates `CreateUser`.
    const form = useForm(users.store(), { name: '', email: '' });

    const submit = (event: FormEvent) => {
        event.preventDefault();
        form.submit();
    };

    return (
        <Layout>
            <h1>New user</h1>
            <form onSubmit={submit}>
                <label>
                    Name
                    <input value={form.data.name} onChange={(event) => form.setData('name', event.target.value)} />
                </label>
                {form.errors.name && <p role="alert">{form.errors.name}</p>}
                <label>
                    Email
                    <input value={form.data.email} onChange={(event) => form.setData('email', event.target.value)} />
                </label>
                {form.errors.email && <p role="alert">{form.errors.email}</p>}
                <button type="submit" disabled={form.processing}>
                    Create
                </button>
            </form>
        </Layout>
    );
}
