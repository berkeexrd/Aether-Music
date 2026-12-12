-- Fix RLS evaluation on INSERT ... RETURNING * and prevent recursive self-queries on cloud_playlists.
-- Helper functions query ONLY cloud_playlist_collaborators (never cloud_playlists).

create or replace function public.is_playlist_collaborator(p_playlist_id uuid)
returns boolean
language sql
stable
security definer
set search_path = public
as $$
  select exists (
    select 1
    from public.cloud_playlist_collaborators c
    where c.playlist_id = p_playlist_id
      and c.user_id = auth.uid()
  );
$$;

create or replace function public.is_playlist_editor(p_playlist_id uuid)
returns boolean
language sql
stable
security definer
set search_path = public
as $$
  select exists (
    select 1
    from public.cloud_playlist_collaborators c
    where c.playlist_id = p_playlist_id
      and c.user_id = auth.uid()
      and c.role = 'editor'
  );
$$;

do $$
declare
  pol record;
begin
  for pol in
    select policyname
    from pg_policies
    where schemaname = 'public'
      and tablename = 'cloud_playlists'
  loop
    execute format('drop policy if exists %I on public.cloud_playlists', pol.policyname);
  end loop;
end $$;

create policy cloud_playlists_select_v2
  on public.cloud_playlists
  for select
  using (
    is_public = true
    or auth.uid() = owner_id
    or public.is_playlist_collaborator(id)
  );

create policy cloud_playlists_insert_v2
  on public.cloud_playlists
  for insert
  with check (auth.uid() = owner_id);

create policy cloud_playlists_update_v2
  on public.cloud_playlists
  for update
  using (
    auth.uid() = owner_id
    or public.is_playlist_editor(id)
  )
  with check (
    auth.uid() = owner_id
    or public.is_playlist_editor(id)
  );

create policy cloud_playlists_delete_v2
  on public.cloud_playlists
  for delete
  using (auth.uid() = owner_id);
