import Layout from '../../components/Layout';
import type { PageProps } from '../../types/generated/pages';

export default function Show({ user }: PageProps<'Users/Show'>) {
    return (
        <Layout>
            <h1>{user.name}</h1>
            <p>{user.email}</p>
        </Layout>
    );
}
