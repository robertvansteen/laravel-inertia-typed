import Layout from '../../components/Layout';
import type { PageProps } from '../../types/generated/pages';

export default function Index({ users, stats }: PageProps<'Users/Index'>) {
    return (
        <Layout>
            <h1>Users</h1>
            <ul>
                {users.map((user) => (
                    <li key={user.id}>{user.name}</li>
                ))}
            </ul>
            {/* Deferred: absent on the first render, loaded right after. */}
            <p>{stats ? `${stats.total} users across ${stats.domains.join(', ')}` : 'Loading statistics…'}</p>
        </Layout>
    );
}
