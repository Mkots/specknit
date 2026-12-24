import { fields } from "./fields";
import { validateRegistration } from "@larkspur/validation";

// GET /register, POST /api/register
export function RegisterForm({ onSubmit, errors }) {
  return (
    <form onSubmit={(event) => onSubmit(validateRegistration(event))}>
      {fields.filter((field) => !field.disabled).map((field) => (
        <label key={field.name}>
          {field.label}
          <input name={field.name} type={field.type} aria-invalid={field.name in errors} />
          {errors[field.name] && <span role="alert">{errors[field.name]}</span>}
        </label>
      ))}
    </form>
  );
}
