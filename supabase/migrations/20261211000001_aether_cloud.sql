-- Aether Music — Supabase Cloud Schema (Auth Profiles, Social, Playlists, Storage)

create extension if not exists pgcrypto;

-- 1. Public user profiles linked 1:1 with auth.users
create table if not exists public.profiles (
  id           uuid primary key references auth.users(id) on delete cascade,
  username     text not null unique,
  login_email  text not null,
  display_name text not null,
  avatar_color text not null default '#7c5cff',
  avatar_url   text,
  banner_url   text,
  bio          text,
  created_at   timestamptz not null default now()
);

create unique index if not exists idx_profiles_username_lower
  on public.profiles (lower(username));

alter table public.profiles enable row level security;

drop policy if exists "Profiles are viewable by everyone" on public.profiles;
create policy "Profiles are viewable by everyone"
  on public.profiles for select using (true);

drop policy if exists "Users can insert own profile" on public.profiles;
create policy "Users can insert own profile"
  on public.profiles for insert with check (auth.uid() = id);

drop policy if exists "Users can update own profile" on public.profiles;
create policy "Users can update own profile"
  on public.profiles for update using (auth.uid() = id);

-- Resolve @username or email -> login_email for username-based sign-in
create or replace function public.resolve_login_email(p_identifier text)
returns text
language sql
security definer
set search_path = public
as $$
  select login_email
  from public.profiles
  where lower(username) = lower(trim(both '@' from trim(p_identifier)))
     or lower(login_email) = lower(trim(p_identifier))
  limit 1;
$$;

-- Check username availability cleanly before signUp
create or replace function public.is_username_available(p_username text)
returns boolean
language sql
security definer
set search_path = public
as $$
  select not exists (
    select 1 from public.profiles
    where lower(username) = lower(trim(both '@' from trim(p_username)))
  );
$$;

-- 2. Social graph (follows)
create table if not exists public.follows (
  follower_id  uuid not null references public.profiles(id) on delete cascade,
  following_id uuid not null references public.profiles(id) on delete cascade,
  created_at   timestamptz not null default now(),
  primary key (follower_id, following_id),
  check (follower_id <> following_id)
);

create index if not exists idx_follows_follower on public.follows (follower_id);
create index if not exists idx_follows_following on public.follows (following_id);

alter table public.follows enable row level security;

drop policy if exists "Follows are viewable by everyone" on public.follows;
create policy "Follows are viewable by everyone"
  on public.follows for select using (true);

drop policy if exists "Users can follow others" on public.follows;
create policy "Users can follow others"
  on public.follows for insert with check (auth.uid() = follower_id);

drop policy if exists "Users can unfollow others" on public.follows;
create policy "Users can unfollow others"
  on public.follows for delete using (auth.uid() = follower_id);

-- 3. Liked tracks & listening activity (for profiles & friend activity)
create table if not exists public.user_likes (
  user_id   uuid not null references public.profiles(id) on delete cascade,
  track_id  text not null,
  track     jsonb not null,
  liked_at  timestamptz not null default now(),
  primary key (user_id, track_id)
);

alter table public.user_likes enable row level security;

drop policy if exists "User likes are viewable" on public.user_likes;
create policy "User likes are viewable"
  on public.user_likes for select using (true);

drop policy if exists "Users manage own likes" on public.user_likes;
create policy "Users manage own likes"
  on public.user_likes for all using (auth.uid() = user_id) with check (auth.uid() = user_id);

create table if not exists public.user_recent (
  user_id    uuid not null references public.profiles(id) on delete cascade,
  track_id   text not null,
  track      jsonb not null,
  play_count int not null default 1,
  played_at  timestamptz not null default now(),
  primary key (user_id, track_id)
);

create index if not exists idx_user_recent_played on public.user_recent (user_id, played_at desc);

alter table public.user_recent enable row level security;

drop policy if exists "User recent plays are viewable" on public.user_recent;
create policy "User recent plays are viewable"
  on public.user_recent for select using (true);

drop policy if exists "Users manage own recent plays" on public.user_recent;
create policy "Users manage own recent plays"
  on public.user_recent for all using (auth.uid() = user_id) with check (auth.uid() = user_id);

create or replace function public.record_cloud_play(p_track jsonb)
returns void
language plpgsql
security definer
set search_path = public
as $$
declare
  uid uuid := auth.uid();
  tid text := p_track->>'id';
begin
  if uid is null or tid is null or tid = '' then
    return;
  end if;
  insert into public.user_recent (user_id, track_id, track, play_count, played_at)
  values (uid, tid, p_track, 1, now())
  on conflict (user_id, track_id) do update
    set track = excluded.track,
        play_count = public.user_recent.play_count + 1,
        played_at = now();
end;
$$;

-- 4. Collaborative cloud playlists (public/private + viewer/editor roles)
create table if not exists public.cloud_playlists (
  id          uuid primary key default gen_random_uuid(),
  owner_id    uuid not null references public.profiles(id) on delete cascade,
  name        text not null,
  description text,
  is_public   boolean not null default true,
  invite_code text unique,
  created_at  timestamptz not null default now(),
  updated_at  timestamptz not null default now()
);

create table if not exists public.cloud_playlist_collaborators (
  playlist_id uuid not null references public.cloud_playlists(id) on delete cascade,
  user_id     uuid not null references public.profiles(id) on delete cascade,
  role        text not null check (role in ('viewer', 'editor')),
  created_at  timestamptz not null default now(),
  primary key (playlist_id, user_id)
);

create table if not exists public.cloud_playlist_tracks (
  playlist_id uuid not null references public.cloud_playlists(id) on delete cascade,
  track_id    text not null,
  track       jsonb not null,
  position    int not null default 0,
  added_at    timestamptz not null default now(),
  primary key (playlist_id, track_id)
);

create index if not exists idx_cloud_playlist_tracks_pos
  on public.cloud_playlist_tracks (playlist_id, position);

create or replace function public.can_view_playlist(p_playlist_id uuid)
returns boolean
language sql
stable
security definer
set search_path = public
as $$
  select exists (
    select 1 from public.cloud_playlists p
    where p.id = p_playlist_id
      and (
        p.is_public = true
        or p.owner_id = auth.uid()
        or exists (
          select 1 from public.cloud_playlist_collaborators c
          where c.playlist_id = p.id and c.user_id = auth.uid()
        )
      )
  );
$$;

create or replace function public.can_edit_playlist(p_playlist_id uuid)
returns boolean
language sql
stable
security definer
set search_path = public
as $$
  select exists (
    select 1 from public.cloud_playlists p
    where p.id = p_playlist_id
      and (
        p.owner_id = auth.uid()
        or exists (
          select 1 from public.cloud_playlist_collaborators c
          where c.playlist_id = p.id and c.user_id = auth.uid() and c.role = 'editor'
        )
      )
  );
$$;

alter table public.cloud_playlists enable row level security;
alter table public.cloud_playlist_collaborators enable row level security;
alter table public.cloud_playlist_tracks enable row level security;

drop policy if exists "Playlists viewable if public or member" on public.cloud_playlists;
create policy "Playlists viewable if public or member"
  on public.cloud_playlists for select using (public.can_view_playlist(id));

drop policy if exists "Owners create playlists" on public.cloud_playlists;
create policy "Owners create playlists"
  on public.cloud_playlists for insert with check (auth.uid() = owner_id);

drop policy if exists "Owners or editors update playlists" on public.cloud_playlists;
create policy "Owners or editors update playlists"
  on public.cloud_playlists for update using (public.can_edit_playlist(id));

drop policy if exists "Owners delete playlists" on public.cloud_playlists;
create policy "Owners delete playlists"
  on public.cloud_playlists for delete using (auth.uid() = owner_id);

drop policy if exists "Members view collaborators" on public.cloud_playlist_collaborators;
create policy "Members view collaborators"
  on public.cloud_playlist_collaborators for select using (public.can_view_playlist(playlist_id));

drop policy if exists "Owners manage collaborators" on public.cloud_playlist_collaborators;
create policy "Owners manage collaborators"
  on public.cloud_playlist_collaborators for all
  using (exists (select 1 from public.cloud_playlists p where p.id = playlist_id and p.owner_id = auth.uid()))
  with check (exists (select 1 from public.cloud_playlists p where p.id = playlist_id and p.owner_id = auth.uid()));

drop policy if exists "Collaborators can leave" on public.cloud_playlist_collaborators;
create policy "Collaborators can leave"
  on public.cloud_playlist_collaborators for delete using (auth.uid() = user_id);

drop policy if exists "Tracks viewable if playlist viewable" on public.cloud_playlist_tracks;
create policy "Tracks viewable if playlist viewable"
  on public.cloud_playlist_tracks for select using (public.can_view_playlist(playlist_id));

drop policy if exists "Editors manage playlist tracks" on public.cloud_playlist_tracks;
create policy "Editors manage playlist tracks"
  on public.cloud_playlist_tracks for all
  using (public.can_edit_playlist(playlist_id))
  with check (public.can_edit_playlist(playlist_id));

create or replace function public.join_cloud_playlist_by_code(p_code text)
returns uuid
language plpgsql
security definer
set search_path = public
as $$
declare
  uid uuid := auth.uid();
  pid uuid;
  own uuid;
begin
  if uid is null then
    raise exception 'Sign in required';
  end if;
  select id, owner_id into pid, own
  from public.cloud_playlists
  where upper(invite_code) = upper(trim(p_code))
  limit 1;
  if pid is null then
    raise exception 'Invalid playlist invite code';
  end if;
  if own <> uid then
    insert into public.cloud_playlist_collaborators (playlist_id, user_id, role)
    values (pid, uid, 'viewer')
    on conflict (playlist_id, user_id) do nothing;
  end if;
  return pid;
end;
$$;

-- 5. Storage bucket for public user avatars & banners
insert into storage.buckets (id, name, public)
values ('profile-media', 'profile-media', true)
on conflict (id) do update set public = true;

drop policy if exists "Profile media public read" on storage.objects;
create policy "Profile media public read"
  on storage.objects for select
  using (bucket_id = 'profile-media');

drop policy if exists "Users upload own profile media" on storage.objects;
create policy "Users upload own profile media"
  on storage.objects for insert
  with check (
    bucket_id = 'profile-media'
    and auth.uid() is not null
    and (storage.foldername(name))[1] = auth.uid()::text
  );

drop policy if exists "Users update own profile media" on storage.objects;
create policy "Users update own profile media"
  on storage.objects for update
  using (
    bucket_id = 'profile-media'
    and auth.uid() is not null
    and (storage.foldername(name))[1] = auth.uid()::text
  );

drop policy if exists "Users delete own profile media" on storage.objects;
create policy "Users delete own profile media"
  on storage.objects for delete
  using (
    bucket_id = 'profile-media'
    and auth.uid() is not null
    and (storage.foldername(name))[1] = auth.uid()::text
  );
