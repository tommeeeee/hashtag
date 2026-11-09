export type IdentityFields = {
  name: string;
  lastName?: string;
  age: string;
  location: string;
  occupation: string;
};

export const MAX_SELF_STORY_LENGTH = 6000;

export function identityPrefix(fields: IdentityFields): string {
  const clauses: string[] = [];
  const fullName = [fields.name.trim(), fields.lastName?.trim()].filter(Boolean).join(' ');
  if (fullName) clauses.push(`My name is ${fullName}`);
  if (fields.age.trim()) clauses.push(`I am ${fields.age.trim()} years old`);
  if (fields.location.trim()) clauses.push(`I live in ${fields.location.trim()}`);
  if (fields.occupation.trim()) clauses.push(`My current activity is ${fields.occupation.trim()}`);
  return clauses.length ? `${clauses.join('. ')}. ` : '';
}

export function prepareSelfStory(fields: IdentityFields, story: string) {
  const prefix = identityPrefix(fields);
  const trimmed = story.trim();
  const prompt = prefix && !trimmed.startsWith(prefix) ? prefix + trimmed : trimmed;
  // Match Rust's chars().count(), including emoji as one Unicode scalar value.
  const length = Array.from(prompt.trim()).length;
  return {prompt, length, overLimit: length > MAX_SELF_STORY_LENGTH};
}
