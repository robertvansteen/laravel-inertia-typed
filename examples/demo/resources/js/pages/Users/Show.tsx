import type { PageProps } from '../../types/generated/pages';

export default function Show({ user }: PageProps<'Users/Show'>) {
    return (
        <main>
            <h1>{user.name}</h1>
            <p>{user.email}</p>
        </main>
    );
}
