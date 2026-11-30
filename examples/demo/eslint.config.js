import js from '@eslint/js';
import tseslint from 'typescript-eslint';

// Inertia's own hooks and components take any props, URL and body. Pages import the typed
// wrappers from the generated `react.ts` instead, which is the one module allowed to wrap them.
const untypedInertia = {
    message: "Import it from 'resources/js/types/generated/react', whose version is typed by the Rust types.",
};

export default tseslint.config(
    { ignores: ['public/**', 'resources/js/types/generated/**'] },
    js.configs.recommended,
    ...tseslint.configs.recommended,
    {
        files: ['resources/js/**/*.{ts,tsx}'],
        rules: {
            'no-restricted-imports': [
                'error',
                {
                    paths: [
                        { name: '@inertiajs/react', importNames: ['usePage', 'useForm', 'router', 'Link'], ...untypedInertia },
                        { name: '@inertiajs/core', importNames: ['router'], ...untypedInertia },
                    ],
                },
            ],
            '@typescript-eslint/no-unused-vars': ['error', { argsIgnorePattern: '^_', varsIgnorePattern: '^_' }],
        },
    },
);
