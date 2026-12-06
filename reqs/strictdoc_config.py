from strictdoc.core.project_config import ProjectConfig


def create_config() -> ProjectConfig:
    return ProjectConfig(
        project_title="OxideRTOS",
        project_features=[
            "TABLE_SCREEN",
            "TRACEABILITY_SCREEN",
            "DEEP_TRACEABILITY_SCREEN",
            "SEARCH",
            # The traceability matrix screen in StrictDoc 0.30.1 raises
            # is_normative_node on included documents. Parent links are still
            # checked when the traceability graph is built, and the
            # traceability screens below show them.
        ],
        grammars={
            "@oxide": "grammar/oxide_rtos.sgra",
        },
    )
