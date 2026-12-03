macro_rules! impl_analysis_node {
    (
        node = $node:ident,
        state = $state:ty,
        name = $name:literal,
        $(emitted_events = $emitted:expr_2021,)?
        dependencies = [$($dependency:expr_2021 => $dependency_ty:ty),* $(,)?],
        $(on_replay_meta = |$meta_self:ident, $meta:ident| $on_replay_meta:block,)?
        $(arena_geometry = $arena_field:ident,)?
        $(ball_shape = $ball_field:ident,)?
        $(project_events = |$project_self:ident| $project_events:block,)?
        $(project_new_events = |$new_self:ident, $new_cursor:ident| $project_new_events:block,)?
        call = $field:ident.$method:ident
        $(, finish = $finish_field:ident.$finish_method:ident)?
        $(,)?
    ) => {
        impl Default for $node {
            fn default() -> Self {
                Self::new()
            }
        }

        impl AnalysisNode for $node {
            type State = $state;

            fn name(&self) -> &'static str {
                $name
            }

            $(
                fn emitted_events(
                    &self,
                ) -> &'static [$crate::stats::calculators::EmittedEvent] {
                    $emitted
                }
            )?

            fn dependencies(&self) -> Vec<AnalysisDependency> {
                vec![$($dependency),*]
            }

            $(
                fn on_replay_meta(
                    &mut self,
                    $meta: &ReplayMeta,
                ) -> SubtrActorResult<()> {
                    let $meta_self = self;
                    $on_replay_meta
                }
            )?

            $(
                fn on_arena_geometry(&mut self, arena: &$crate::ArenaGeometry) {
                    self.$arena_field.set_arena_geometry(*arena);
                }
            )?

            $(
                fn on_ball_shape(&mut self, ball: &$crate::BallShape) {
                    self.$ball_field.set_ball_shape(*ball);
                }
            )?

            $(
                fn project_events(
                    &self,
                    _ctx: &AnalysisStateContext<'_>,
                ) -> SubtrActorResult<Vec<$crate::Event>> {
                    let $project_self = self;
                    Ok($project_events)
                }
            )?

            $(
                fn project_new_events(
                    &self,
                    _ctx: &AnalysisStateContext<'_>,
                    $new_cursor: &mut $crate::stats::analysis_graph::ProjectionCursor,
                ) -> SubtrActorResult<Option<Vec<$crate::Event>>> {
                    let $new_self = self;
                    Ok($project_new_events)
                }
            )?

            fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
                let _ = ctx;
                self.$field.$method($(ctx.get::<$dependency_ty>()?),*)
            }

            $(
                fn finish(&mut self, _ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
                    self.$finish_field.$finish_method()
                }
            )?

            fn state(&self) -> &Self::State {
                &self.$field
            }
        }

        // Constructor used by `*_dependency()` helpers when this node is depended
        // on. Nodes are otherwise instantiated by type through the registry, so a
        // node with no dependents legitimately leaves this unused.
        #[allow(dead_code)]
        pub(crate) fn boxed_default() -> Box<dyn AnalysisNodeDyn> {
            Box::new($node::new())
        }
    };

    (
        node = $node:ident,
        state = $state:ty,
        name = $name:literal,
        $(emitted_events = $emitted:expr_2021,)?
        dependencies = [$($dependency:expr_2021 => $dependency_ty:ty),* $(,)?],
        $(on_replay_meta = |$meta_self:ident, $meta:ident| $on_replay_meta:block,)?
        $(arena_geometry = $arena_field:ident,)?
        $(ball_shape = $ball_field:ident,)?
        $(project_events = |$project_self:ident| $project_events:block,)?
        $(project_new_events = |$new_self:ident, $new_cursor:ident| $project_new_events:block,)?
        update_state = $field:ident.$method:ident
        $(, finish = $finish_field:ident.$finish_method:ident)?
        $(,)?
    ) => {
        impl Default for $node {
            fn default() -> Self {
                Self::new()
            }
        }

        impl AnalysisNode for $node {
            type State = $state;

            fn name(&self) -> &'static str {
                $name
            }

            $(
                fn emitted_events(
                    &self,
                ) -> &'static [$crate::stats::calculators::EmittedEvent] {
                    $emitted
                }
            )?

            fn dependencies(&self) -> Vec<AnalysisDependency> {
                vec![$($dependency),*]
            }

            $(
                fn on_replay_meta(
                    &mut self,
                    $meta: &ReplayMeta,
                ) -> SubtrActorResult<()> {
                    let $meta_self = self;
                    $on_replay_meta
                }
            )?

            $(
                fn on_arena_geometry(&mut self, arena: &$crate::ArenaGeometry) {
                    self.$arena_field.set_arena_geometry(*arena);
                }
            )?

            $(
                fn on_ball_shape(&mut self, ball: &$crate::BallShape) {
                    self.$ball_field.set_ball_shape(*ball);
                }
            )?

            $(
                fn project_events(
                    &self,
                    _ctx: &AnalysisStateContext<'_>,
                ) -> SubtrActorResult<Vec<$crate::Event>> {
                    let $project_self = self;
                    Ok($project_events)
                }
            )?

            $(
                fn project_new_events(
                    &self,
                    _ctx: &AnalysisStateContext<'_>,
                    $new_cursor: &mut $crate::stats::analysis_graph::ProjectionCursor,
                ) -> SubtrActorResult<Option<Vec<$crate::Event>>> {
                    let $new_self = self;
                    Ok($project_new_events)
                }
            )?

            fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
                let _ = ctx;
                self.state = self.$field.$method($(ctx.get::<$dependency_ty>()?),*);
                Ok(())
            }

            $(
                fn finish(&mut self, _ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
                    self.$finish_field.$finish_method()
                }
            )?

            fn state(&self) -> &Self::State {
                &self.state
            }
        }

        // Constructor used by `*_dependency()` helpers when this node is depended
        // on. Nodes are otherwise instantiated by type through the registry, so a
        // node with no dependents legitimately leaves this unused.
        #[allow(dead_code)]
        pub(crate) fn boxed_default() -> Box<dyn AnalysisNodeDyn> {
            Box::new($node::new())
        }
    };

    (
        node = $node:ident,
        state = $state:ty,
        name = $name:literal,
        $(emitted_events = $emitted:expr_2021,)?
        dependencies = [$($dependency:expr_2021),* $(,)?],
        inputs = {$($binding:ident : $binding_ty:ty),* $(,)?},
        $(on_replay_meta = |$meta_self:ident, $meta:ident| $on_replay_meta:block,)?
        $(arena_geometry = $arena_field:ident,)?
        $(ball_shape = $ball_field:ident,)?
        $(project_events = |$project_self:ident| $project_events:block,)?
        $(project_new_events = |$new_self:ident, $new_cursor:ident| $project_new_events:block,)?
        evaluate = |$eval_self:ident| $evaluate:block,
        $(finish = |$finish_self:ident| $finish:block,)?
        state_ref = |$state_self:ident| $state_ref:expr_2021 $(,)?
    ) => {
        impl Default for $node {
            fn default() -> Self {
                Self::new()
            }
        }

        impl AnalysisNode for $node {
            type State = $state;

            fn name(&self) -> &'static str {
                $name
            }

            $(
                fn emitted_events(
                    &self,
                ) -> &'static [$crate::stats::calculators::EmittedEvent] {
                    $emitted
                }
            )?

            fn dependencies(&self) -> Vec<AnalysisDependency> {
                vec![$($dependency),*]
            }

            $(
                fn on_replay_meta(
                    &mut self,
                    $meta: &ReplayMeta,
                ) -> SubtrActorResult<()> {
                    let $meta_self = self;
                    $on_replay_meta
                }
            )?

            $(
                fn on_arena_geometry(&mut self, arena: &$crate::ArenaGeometry) {
                    self.$arena_field.set_arena_geometry(*arena);
                }
            )?

            $(
                fn on_ball_shape(&mut self, ball: &$crate::BallShape) {
                    self.$ball_field.set_ball_shape(*ball);
                }
            )?

            $(
                fn project_events(
                    &self,
                    _ctx: &AnalysisStateContext<'_>,
                ) -> SubtrActorResult<Vec<$crate::Event>> {
                    let $project_self = self;
                    Ok($project_events)
                }
            )?

            $(
                fn project_new_events(
                    &self,
                    _ctx: &AnalysisStateContext<'_>,
                    $new_cursor: &mut $crate::stats::analysis_graph::ProjectionCursor,
                ) -> SubtrActorResult<Option<Vec<$crate::Event>>> {
                    let $new_self = self;
                    Ok($project_new_events)
                }
            )?

            fn evaluate(&mut self, ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
                let _ = ctx;
                $(let $binding = ctx.get::<$binding_ty>()?;)*
                let $eval_self = self;
                $evaluate
            }

            $(
                fn finish(&mut self, _ctx: &AnalysisStateContext<'_>) -> SubtrActorResult<()> {
                    let $finish_self = self;
                    $finish
                }
            )?

            fn state(&self) -> &Self::State {
                let $state_self = self;
                $state_ref
            }
        }

        // Constructor used by `*_dependency()` helpers when this node is depended
        // on. Nodes are otherwise instantiated by type through the registry, so a
        // node with no dependents legitimately leaves this unused.
        #[allow(dead_code)]
        pub(crate) fn boxed_default() -> Box<dyn AnalysisNodeDyn> {
            Box::new($node::new())
        }
    };
}
