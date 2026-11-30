export default function Show({ id, name }: { id: number; name: string }) {
    return (
        <h1>
            User {id}: {name}
        </h1>
    );
}
