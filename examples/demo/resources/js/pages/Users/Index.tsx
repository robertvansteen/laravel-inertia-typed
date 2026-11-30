import Layout from '../../components/Layout';
import type { PageProps } from '../../types/generated/pages';
import { Link } from '../../types/generated/react';
import { users as routes } from '../../types/generated/routes';

export default function Index({ users, stats }: PageProps<'Users/Index'>) {
    return (
        <Layout>
            <h1>Users</h1>
            <Link href={routes.create()}>New user</Link>
            <ul>
                {users.map((user) => (
                    <li key={user.id}>
                        <Link href={routes.show({ user: user.id })}>{user.name}</Link>
                    </li>
                ))}
            </ul>
            {/* Deferred: absent on the first render, loaded right after. */}
            <p>{stats ? `${stats.total} users across ${stats.domains.join(', ')}` : 'Loading statistics…'}</p>
        </Layout>
    );
}
