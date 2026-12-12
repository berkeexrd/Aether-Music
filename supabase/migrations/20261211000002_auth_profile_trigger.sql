-- Automatically provision public.profiles row when an auth.users account is created.
create or replace function public.handle_new_auth_user()
returns trigger
language plpgsql
security definer
set search_path = public
as $$
declare
  raw_uname text := coalesce(new.raw_user_meta_data->>'username', split_part(coalesce(new.email, ''), '@', 1));
  clean_uname text := lower(regexp_replace(trim(both '@' from raw_uname), '[^a-zA-Z0-9._-]', '', 'g'));
  disp text := coalesce(nullif(trim(new.raw_user_meta_data->>'display_name'), ''), clean_uname);
  color text := coalesce(nullif(trim(new.raw_user_meta_data->>'avatar_color'), ''), '#7c5cff');
begin
  if clean_uname = '' then
    clean_uname := 'user_' || substr(replace(new.id::text, '-', ''), 1, 8);
  end if;
  insert into public.profiles (id, username, login_email, display_name, avatar_color)
  values (new.id, clean_uname, coalesce(new.email, ''), disp, color)
  on conflict (id) do nothing;
  return new;
end;
$$;

drop trigger if exists on_auth_user_created on auth.users;
create trigger on_auth_user_created
  after insert on auth.users
  for each row execute function public.handle_new_auth_user();
