/** What the server would not accept, a line for each field it turned down. */
export default function Errors({ errors, className = 'mt-2 text-sm' }: { errors: object; className?: string }) {
    return Object.entries(errors).map(([field, message]) => (
        <p key={field} role="alert" className={`${className} text-alarm`}>
            {String(message)}
        </p>
    ));
}
