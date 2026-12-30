package io.odalnode.oracle

import eu.europa.ec.eudi.sdjwt.SdJwt
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import java.io.File

/**
 * What the library says about each token of `corpus`, kept in a file under
 * `target/oracle-verdicts`. `scripts/oracle-verdicts.sh` describes the form and checks it.
 *
 * The file is written when the process ends, however it ends, so a run that fails keeps
 * its verdicts too.
 */
class Verdicts(corpus: String) {
    private data class Row(
        val kind: String,
        val id: String,
        val expected: Boolean,
        val actual: Boolean,
        val difference: String?,
        val problems: List<String>,
    )

    private val rows = mutableListOf<Row>()

    init {
        val file = File("target/oracle-verdicts/eudi-sdjwt-${File(corpus).nameWithoutExtension}.json")
        Runtime.getRuntime().addShutdownHook(Thread { keep(file) })
    }

    /** One token. A `difference` is the reason why `actual` is not what is `expected`. */
    fun row(
        kind: String,
        id: String,
        expected: Boolean,
        actual: Boolean,
        difference: String? = null,
        problems: List<String> = emptyList(),
    ) {
        rows += Row(kind, id, expected, actual, difference.takeIf { expected != actual }, problems)
    }

    /**
     * Judge a control: a token of the judge's own, whose verdict is known beforehand.
     * Returns what is wrong with the judge, or nothing.
     */
    fun control(what: String, expected: Boolean, outcome: Outcome): List<String> {
        val accepts = outcome is Outcome.Accepted
        val problems = if (accepts == expected) emptyList() else listOf("$what: the library ${if (accepts) "accepts" else "refuses"} it")
        row("control", what, expected, accepts, problems = problems)
        return problems
    }

    private fun keep(file: File) {
        val jar = File(SdJwt::class.java.protectionDomain.codeSource.location.path).nameWithoutExtension
        fun verdict(accepts: Boolean) = if (accepts) "accept" else "refuse"
        val verdicts = buildJsonObject {
            putJsonObject("judge") {
                put("name", jar.substringBeforeLast('-'))
                put("version", jar.substringAfterLast('-'))
            }
            putJsonArray("rows") {
                for (row in rows) {
                    add(
                        buildJsonObject {
                            put("id", row.id)
                            put("kind", row.kind)
                            put("expected", verdict(row.expected))
                            put("actual", verdict(row.actual))
                            row.difference?.let { put("difference", it) }
                            putJsonArray("problems") { row.problems.forEach { add(it) } }
                        },
                    )
                }
            }
        }
        file.parentFile.mkdirs()
        file.writeText(verdicts.toString())
    }
}
